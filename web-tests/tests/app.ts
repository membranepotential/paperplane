/**
 * Helpers that drive the program through its canvas and its test interface,
 * `window.paperplane` (`crates/paper-app/src/web.rs`). Shared by the specs.
 */
import { writeFileSync } from "node:fs";
import { expect, test, type Page, type TestInfo } from "@playwright/test";
import { APP_PORT, HAS_WEB_BUILD, type Profile } from "../playwright.config";

export type Rect = { x: number; y: number; width: number; height: number; enabled: boolean };
/** What the throw screen is doing (`ThrowStage::told`). */
export type ThrowState = {
  phase: "aiming" | "charging" | "flying" | "landed" | "replay" | "series" | "series-done";
  /**
   * The flight the result card or the replay is about: what the card says of
   * it, the speed really thrown, and how far a part bent at most in degrees
   * (`null` for stiff paper).
   */
  flight: { distance: number; seconds: number; sentence: string; speed: number; bent: number | null } | null;
  /** The paper of that flight, or of the throws of a series (the switch "Paper bends", D73). */
  paper: "stiff" | "bending" | null;
  /**
   * The shape that flight left the hand in (D61): bent in the balance of the
   * air load, or unbent because that balance could not be found. `null` for a
   * plane without a bending model and during a series.
   */
  release: "balanced" | "unsettled" | null;
  /** How many throws of "Throw it 20 times" have been made. */
  series: number | null;
};
export type AppState = {
  ready: boolean;
  backend: "webgpu" | "webgl2" | "other" | null;
  /** The graphics adapter's name; `""` where the browser does not tell it. */
  adapter: string | null;
  /** Whether the adapter draws on the processor. */
  software: boolean | null;
  softwareWarning: boolean;
  /** Mean time of the program's own draw over the last 30 frames, in milliseconds. */
  frameTime: number | null;
  /** Each of those draws in milliseconds, oldest first; the last entry is frame number `frames`. */
  frameTimes: number[];
  screen: "gallery" | "fold" | "shape" | "throw" | null;
  /** `null` in the gallery. */
  step: "fold" | "shape" | "throw" | null;
  layout: "wide" | "narrow" | "too-small" | null;
  sheetOpen: boolean;
  frames: number;
  /**
   * Who asked for each of the last 20 frames, oldest first, such as
   * `412: CursorMoved, next` (`crates/paper-app/src/frames.rs`).
   */
  frameCauses: string[];
  /**
   * Milliseconds after the last frame at which the program draws again by
   * itself: 0 for at once, `null` if it sleeps until the next input.
   */
  wakeAfter: number | null;
  /** How often the browser has woken the program's event loop, set at each wake. */
  wakes: number;
  camera: { eye: [number, number, number]; target: [number, number, number] } | null;
  /** `null` outside the Throw step and for a plane that cannot fly. */
  throw: ThrowState | null;
  controls: Record<string, Rect>;
  /** The dots of the 3D view, in CSS pixels: the points a fold can start from or snap to. */
  marks: { x: number; y: number; kind: "landmark" | "snap-target" }[];
};

/**
 * The share of a test's timeout after which `settle` and `animationFrames` give up. Far more than
 * any animation of the program takes, also in software, and early enough
 * that the test fails with what `settle` says, not with a bare timeout.
 */
const SETTLE_SHARE = 1 / 3;

/** What the profile of the running test promises (`playwright.config.ts`). */
export function profile(testInfo: TestInfo): Profile {
  const promised = testInfo.project.metadata as Partial<Profile>;
  if (!promised.backend || !promised.adapter) throw new Error(`no promise for profile ${testInfo.project.name}`);
  return promised as Profile;
}

/**
 * Fails the test on every console error and page error, and on warnings that
 * come from the program or its shaders. Browsers print their own warnings
 * about experimental features; those are not ours.
 */
export function watchConsole(page: Page): string[] {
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

export async function state(page: Page): Promise<AppState> {
  return page.evaluate(() => {
    const app = (window as unknown as { paperplane: AppState }).paperplane;
    return JSON.parse(JSON.stringify(app)) as AppState;
  });
}

/** Opens the page, with `query` such as `?journal=full`. The program starts in the plane gallery. */
export async function open(page: Page, query = ""): Promise<string[]> {
  expect(HAS_WEB_BUILD, "no web build in dist/: run `trunk build --release` in the repository root first").toBe(true);
  const problems = watchConsole(page);
  await page.goto(`http://localhost:${APP_PORT}/index.html${query}`);
  // The bound is the test's own timeout: software rendering starts slowly.
  // A program that cannot start says why in the page instead of "Loading";
  // the test then fails at once with that sentence. Seen in Firefox while
  // other programs used the graphics card: "the GPU adapter refused to
  // open a device: OperationError: Not enough memory left".
  const refusal = await page.waitForFunction(
    () => {
      // The answer must be truthy for Playwright to stop waiting.
      if ((window as unknown as { paperplane: AppState }).paperplane.ready) return "ready";
      const status = document.getElementById("status");
      const text = status && !status.hidden ? (status.textContent ?? "") : "";
      return text !== "" && !text.startsWith("Loading") ? text : false;
    },
    null,
    { timeout: 0 },
  );
  const said = await refusal.jsonValue();
  if (said !== "ready") throw new Error(`the program did not start. The page says: ${said}`);
  await expect(page.locator("#status")).toBeHidden();
  return problems;
}

/**
 * Opens the page and chooses the Classic dart in the gallery: its card opens
 * the plane's page, and "Fold it step by step" there opens the Fold step.
 */
export async function openDart(page: Page, testInfo: TestInfo): Promise<string[]> {
  const problems = await open(page);
  await press(page, "plane-classic_dart", testInfo);
  await press(page, "gallery-fold", testInfo);
  await expect.poll(async () => (await state(page)).step).toBe("fold");
  await settle(page);
  return problems;
}

/**
 * Waits for `ticks` animation frames of the browser. A browser whose
 * compositor stands still gives none, and the program, which draws in
 * animation frames, cannot draw then; the test fails with that sentence
 * after a third of its timeout instead of running into the bare timeout.
 * Seen once in Firefox while other programs used the graphics card.
 */
export async function animationFrames(page: Page, ticks: number) {
  const patience = test.info().timeout * SETTLE_SHARE;
  const came = await page.evaluate(
    ({ ticks, patience }) =>
      new Promise<boolean>((done) => {
        const stalled = setTimeout(() => done(false), patience);
        const tick = (left: number) => {
          if (left > 0) return requestAnimationFrame(() => tick(left - 1));
          clearTimeout(stalled);
          done(true);
        };
        tick(ticks);
      }),
    { ticks, patience },
  );
  if (!came) {
    const seconds = Math.round(patience / 1000);
    throw new Error(`the browser gave no ${ticks} animation frames in ${seconds} s: it does not draw, so the program cannot`);
  }
}

/** Makes the program draw a frame without changing anything: a pointer move onto the top bar's corner. */
export async function redraw(page: Page) {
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
 * frame count that stands still for some animation frames of the browser
 * means that the action is done. Counted in the browser's frames, not in
 * time, so a loaded machine only makes it slower.
 *
 * A program that never comes to rest fails the test here, after a third of
 * the test's timeout, with the program's own record of who asked for its
 * last frames.
 */
export async function settle(page: Page) {
  /** Milliseconds: a frame the program has asked for within this time is still to come. */
  const SOON = 400;
  const giveUp = Date.now() + test.info().timeout * SETTLE_SHARE;
  await animationFrames(page, 2);
  let last = -1;
  while (Date.now() < giveUp) {
    await animationFrames(page, 4);
    const { frames, wakeAfter } = await state(page);
    // At rest: no frame in four browser frames, and none due soon. The
    // program works a plane out for flight 0.3 s after the last input, in a
    // frame it wakes itself for; a text cursor that blinks or a tooltip
    // that waits wakes it later than `SOON` and does not count.
    if (frames === last && (wakeAfter === null || wakeAfter > SOON)) return;
    last = frames;
  }
  const { frames, frameCauses } = await state(page);
  const seconds = Math.round((test.info().timeout * SETTLE_SHARE) / 1000);
  throw new Error(
    `the program does not come to rest: after ${seconds} s it has drawn ${frames} frames and still draws. ` +
      `Who asked for the last ${frameCauses.length} frames (frame: causes):\n${frameCauses.join("\n")}`,
  );
}

/**
 * Waits until control `name` is on screen and on. For a moment after the
 * throw screen became another, its controls are off and take no press (D92,
 * `Session::takes_presses`); a press then would be lost.
 */
export async function untilOn(page: Page, name: string) {
  await expect
    .poll(async () => (await state(page)).controls[name]?.enabled ?? false, {
      message: `control ${name} is on`,
      timeout: test.info().timeout * SETTLE_SHARE,
    })
    .toBe(true);
}

/** Taps with a finger on a phone and clicks with the mouse elsewhere, in the middle of a control. */
export async function press(page: Page, name: string, testInfo: TestInfo) {
  const rect = (await state(page)).controls[name];
  expect(rect, `control ${name} is on screen`).toBeTruthy();
  const [x, y] = [rect.x + rect.width / 2, rect.y + rect.height / 2];
  if (testInfo.project.use.hasTouch) await page.touchscreen.tap(x, y);
  else await page.mouse.click(x, y);
  await settle(page);
}

/** What `pixels` measures of the canvas. */
export type Pixels = { luma: number[]; spread: number; png?: string };

/**
 * Measures the canvas as the program draws it, in the animation frame of a
 * redraw: headless Firefox screenshots every WebGPU canvas as black, and a
 * canvas is only readable until the browser shows the frame. A pointer move
 * onto the top bar's corner makes the program draw again without changing
 * anything. Returns the brightness of every fourth pixel inside `area` (CSS
 * pixels) and its spread, and with `png` the whole canvas as a PNG data URL.
 */
export async function pixels(page: Page, area: { x: number; y: number; width: number; height: number }, png = false) {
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

const SCREENSHOTS = process.env.PAPERPLANE_SCREENSHOTS;

/** Saves what the canvas shows as `browser-<name>.png` if PAPERPLANE_SCREENSHOTS names a folder. */
export async function saveScreenshot(page: Page, name: string) {
  if (!SCREENSHOTS) return;
  const { png } = await pixels(page, { x: 0, y: 0, width: 1, height: 1 }, true);
  writeFileSync(`${SCREENSHOTS}/browser-${name}.png`, Buffer.from(png!.split(",")[1], "base64"));
}
