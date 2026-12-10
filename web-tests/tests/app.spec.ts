import { expect, test, type Browser, type TestInfo } from "@playwright/test";
import {
  animationFrames,
  open,
  openDart,
  pixels,
  press,
  profile,
  saveScreenshot,
  settle,
  state,
  type AppState,
  type Rect,
  redraw,
} from "./app";
import { APP_PORT } from "../playwright.config";

function meanDifference(a: number[], b: number[]) {
  let sum = 0;
  for (let i = 0; i < a.length; i++) sum += Math.abs(a[i] - b[i]);
  return sum / a.length;
}

test("the program starts in the gallery and a plane opens in the Fold step", { tag: "@software" }, async ({ page }, testInfo) => {
  const problems = await open(page);
  const gallery = await state(page);
  expect(gallery.backend).toBe(profile(testInfo).backend);
  expect(gallery.screen).toBe("gallery");
  expect(gallery.step).toBeNull();
  expect(gallery.controls.view, "the gallery covers the 3D view").toBeUndefined();
  // On a phone the later planes are below the screen's edge until the player scrolls.
  expect(gallery.controls["plane-nakamura_lock"], "the gallery lists more than one plane").toBeTruthy();
  await saveScreenshot(page, `${testInfo.project.name}-gallery`);

  await press(page, "plane-classic_dart", testInfo);
  expect((await state(page)).step, "a card opens the plane's page in the gallery").toBeNull();
  await press(page, "gallery-fold", testInfo);
  await expect.poll(async () => (await state(page)).screen).toBe("fold");
  await settle(page);
  const app = await state(page);
  expect(app.step).toBe("fold");

  const view = app.controls.view;
  expect(view, "the 3D view is registered").toBeTruthy();
  const shown = await pixels(page, view);
  expect(shown.spread, "the view shows a picture, not one colour").toBeGreaterThan(8);
  await saveScreenshot(page, testInfo.project.name);
  expect(problems).toEqual([]);
});

/**
 * The window draws only on input or while something moves. A frame that
 * asks for the next one without a reason would drain a phone's battery.
 * Counted in the browser's animation frames, about a second each way: the
 * program may still draw what it scheduled, such as a tooltip, but must then
 * stay quiet.
 */
test("an idle program stops drawing, in the gallery and in a step", { tag: "@software" }, async ({ page }, testInfo) => {
  const problems = await open(page);
  const drawnDuring = async (ticks: number) => {
    const before = (await state(page)).frames;
    await animationFrames(page, ticks);
    return (await state(page)).frames - before;
  };
  const idle = async (where: string) => {
    // `settle` fails with who asked for the last frames if the program never rests.
    await settle(page);
    const drawn = await drawnDuring(60);
    const causes = (await state(page)).frameCauses.slice(-Math.max(drawn, 1)).join("\n");
    expect(drawn, `frames drawn in 60 idle browser frames ${where}; who asked:\n${causes}`).toBe(0);
  };
  await idle("in the gallery");
  await press(page, "plane-classic_dart", testInfo);
  await idle("on the page of a plane");
  await press(page, "gallery-fold", testInfo);
  await expect.poll(async () => (await state(page)).step).toBe("fold");
  await idle("in the Fold step");
  expect(problems).toEqual([]);
});

/**
 * The program keeps a record of who asked for each frame (`frames.rs`), for
 * the day frames do not stop. A frame the GPU drew is not drawn again; only
 * one it did not draw is retried (`graphics/faults.rs`).
 */
test("each frame has a cause on record, and a drawn frame is not drawn again", { tag: "@software" }, async ({ page }) => {
  const problems = await open(page);
  await settle(page);
  const before = await state(page);
  await redraw(page);
  const after = await state(page);
  const drawn = after.frames - before.frames;
  expect(drawn, "a pointer move draws a frame").toBeGreaterThanOrEqual(1);
  expect(drawn, "the record holds them all").toBeLessThanOrEqual(after.frameCauses.length);
  const causes = after.frameCauses.slice(-drawn);
  expect(causes[0], "the first frame names the pointer move").toMatch(new RegExp(`^${before.frames + 1}: .*CursorMoved`));
  expect(causes.filter((line) => line.includes("retry")), "nothing to retry").toEqual([]);
  expect(problems).toEqual([]);
});

/**
 * When the time a frame asked for comes, the event loop wakes once and asks
 * the browser for an animation frame. It used to keep the time that had
 * passed, and winit's web runner then woke it again at once, and again,
 * until the animation frame came: in a hidden tab, which gets no animation
 * frames, for ever. The browser's animation frames come 100 ms late here,
 * as on a busy page, so that such a spin would show. The page opens a
 * plane, whose flight the program works out in a frame it wakes itself for
 * after the player rests.
 */
test("a timer wakes the event loop once, not until the next animation frame", async ({ page }, testInfo) => {
  await page.addInitScript(() => {
    const later = new Map<number, number>();
    const request = window.requestAnimationFrame.bind(window);
    const cancel = window.cancelAnimationFrame.bind(window);
    let next = 1;
    window.requestAnimationFrame = (callback) => {
      const id = next++;
      later.set(id, window.setTimeout(() => later.set(id, -request(callback)), 100));
      return id;
    };
    window.cancelAnimationFrame = (id) => {
      const pending = later.get(id);
      if (pending === undefined) return;
      if (pending < 0) cancel(-pending);
      else window.clearTimeout(pending);
      later.delete(id);
    };
  });
  const problems = await open(page);
  await settle(page);
  const before = await state(page);
  await press(page, "plane-classic_dart", testInfo);
  // `press` waits until the program rests: after the timer's frame.
  await page.waitForTimeout(1000);
  const after = await state(page);
  const frames = after.frames - before.frames;
  const timers = after.frameCauses.slice(-frames).filter((line) => line.includes("timer"));
  expect(timers.length, `a frame the timer asked for:\n${after.frameCauses.join("\n")}`).toBeGreaterThanOrEqual(1);
  // Each frame takes a wake for its animation frame and one for what asked
  // for it; a spin takes one every 4 ms or so while the frame is late.
  const wakes = after.wakes - before.wakes;
  testInfo.annotations.push({ type: "wakes", description: `${wakes} wakes for ${frames} frames` });
  expect(wakes, `${wakes} wakes of the event loop for ${frames} frames`).toBeLessThanOrEqual(3 * frames + 10);
  expect(problems).toEqual([]);
});

/**
 * A download that fails leaves no "Loading" for ever: the page says what
 * failed and offers to load again, which then works.
 */
test("a failed download says so and loads again", async ({ page }) => {
  await page.route("**/*.wasm", (route) => route.abort());
  await page.goto(`http://localhost:${APP_PORT}/index.html`);
  await expect(page.locator("#status")).toContainText("Paperplane could not load");
  await page.unroute("**/*.wasm");
  await page.locator("#load-again").click();
  await page.waitForFunction(() => (window as unknown as { paperplane: AppState }).paperplane.ready, null, { timeout: 0 });
  await expect(page.locator("#status")).toBeHidden();
});

test("the menu opens the gallery again", async ({ page }, testInfo) => {
  const problems = await openDart(page, testInfo);
  await press(page, "step-shape", testInfo);
  await press(page, "app-menu", testInfo);
  await press(page, "menu-gallery", testInfo);
  await expect.poll(async () => (await state(page)).screen).toBe("gallery");
  await press(page, "step-shape", testInfo);
  await expect.poll(async () => (await state(page)).step, "the step control leaves the gallery").toBe("shape");
  expect(problems).toEqual([]);
});

test("the three steps can be chosen and each changes the view", { tag: "@software" }, async ({ page }, testInfo) => {
  const problems = await openDart(page, testInfo);
  const view = (await state(page)).controls.view;
  let before = (await pixels(page, view)).luma;
  for (const step of ["shape", "throw", "fold"] as const) {
    const drawn = (await state(page)).frames;
    await press(page, `step-${step}`, testInfo);
    await expect.poll(async () => (await state(page)).step).toBe(step);
    expect((await state(page)).frames, `frames are drawn for ${step}`).toBeGreaterThan(drawn);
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
    // Narrow below 720 CSS pixels of width, and in every window lower than 480.
    expect(layout).toBe(size.width < 720 || size.height < 480 ? "narrow" : "wide");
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

/**
 * Opens the Shape step in a window of its own with `ratio` device pixels per
 * CSS pixel and drags on the view. Not the Fold step: there a drag that
 * starts on the paper draws a fold line.
 */
async function eyeAfterDrag(browser: Browser, testInfo: TestInfo, ratio: number) {
  const context = await browser.newContext({ viewport: { width: 1000, height: 700 }, deviceScaleFactor: ratio });
  const page = await context.newPage();
  const problems = await openDart(page, testInfo);
  await press(page, "step-shape", testInfo);
  const app = await state(page);
  const view = app.controls.view;
  const [x, y] = [view.x + view.width / 2, view.y + view.height / 2];
  // One frame per event, so that each window sees the same path.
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
  // Two windows, each opened and driven to the Shape step.
  test.slow();
  const one = await eyeAfterDrag(browser, testInfo, 1);
  const two = await eyeAfterDrag(browser, testInfo, 2);
  expect([one.devicePixelRatio, two.devicePixelRatio], "the windows differ in their pixel ratio").toEqual([1, 2]);
  const distance = (a: number[], b: number[]) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
  expect(distance(one.start, one.eye), "the drag turns the camera").toBeGreaterThan(0.05);
  expect(distance(one.eye, two.eye), "by the same angle at both ratios").toBeLessThan(1e-6);
  expect([...one.problems, ...two.problems]).toEqual([]);
});
