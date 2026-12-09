import { writeFileSync } from "node:fs";
import { expect, test, type Page, type TestInfo } from "@playwright/test";
import { APP_PORT, HAS_WEB_BUILD } from "../playwright.config";

// Chromium draws in software here, and four profiles share the CPU.
test.describe.configure({ timeout: 90_000 });

/** The test interface the program fills after every frame (`crates/paper-app/src/web.rs`). */
type Rect = { x: number; y: number; width: number; height: number; enabled: boolean };
type AppState = {
  ready: boolean;
  backend: "webgpu" | "webgl2" | "other" | null;
  step: "fold" | "shape" | "throw" | null;
  layout: "wide" | "narrow" | null;
  sheetOpen: boolean;
  frames: number;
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

/** Lets the program draw the frames that follow an action. */
async function settle(page: Page) {
  await page.evaluate(
    () => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done, 100)))),
  );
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

test("the program starts on the expected graphics API and draws", async ({ page }, testInfo) => {
  const problems = await open(page, testInfo);
  const app = await state(page);
  expect(app.backend).toBe(profile(testInfo).backend);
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

test("the three steps can be chosen and each changes the view", async ({ page }, testInfo) => {
  const problems = await open(page, testInfo);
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
  const problems = await open(page, testInfo);
  expect((await state(page)).layout).toBe("narrow");
  expect((await state(page)).controls["sheet-body"]).toBeUndefined();
  await press(page, "sheet-grip", testInfo);
  await expect.poll(async () => (await state(page)).sheetOpen).toBe(true);
  await expect.poll(async () => (await state(page)).controls["sheet-body"]?.height ?? 0).toBeGreaterThan(200);
  await saveScreenshot(page, "phone-sheet");
  expect(problems).toEqual([]);
});

test("the canvas fills the window and stays sharp after a resize", async ({ page }, testInfo) => {
  const problems = await open(page, testInfo);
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
