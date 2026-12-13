/**
 * The switch "Paper bends" in the browser (D73 in docs/interface/README.md):
 * on, the bending is worked out and the next throw flies bending paper,
 * bends, and lands with the bend on the card; off again, "Throw again"
 * repeats the same throw with stiff paper.
 *
 * The browser has no second thread, so the bending is worked out inside a
 * frame and the bending flight costs the frames it is computed in. Since W5
 * both papers fold up by the bending model's rule (D68), so the model is
 * worked out on entering the Throw step with the switch off, followed by the
 * test throws of the mark "can fold up" for stiff paper (D77: the dart holds
 * at the top of the slider, so three test throws there). The test measures
 * all of it from the program's own draw times (`frameTimes`, which hold the
 * physics of the frame) and writes them into the test's annotations.
 */
import { expect, test, type Page, type TestInfo } from "@playwright/test";
import { open, press, settle, state, untilOn, type ThrowState } from "./app";

async function thrown(page: Page): Promise<ThrowState> {
  const told = (await state(page)).throw;
  expect(told, "the Throw step is open with a plane that flies").toBeTruthy();
  return told as ThrowState;
}

/**
 * The program's draw time of every frame drawn after `act` until `done` is
 * true, in milliseconds, by frame number. Read often enough that no frame
 * falls out of the last 30 that `frameTimes` holds.
 */
async function drawTimesUntil(
  page: Page,
  act: () => Promise<void>,
  done: () => Promise<boolean>,
): Promise<Map<number, number>> {
  const times = new Map<number, number>();
  const after = (await state(page)).frames;
  await act();
  const giveUp = Date.now() + (test.info().timeout * 2) / 3;
  while (Date.now() < giveUp) {
    const { frames, frameTimes } = await state(page);
    frameTimes.forEach((ms, i) => {
      const frame = frames - (frameTimes.length - 1 - i);
      if (frame > after) times.set(frame, ms);
    });
    // Not before the program drew a frame for `act`: until then `done` can
    // read the sleep that came before it.
    if (times.size > 0 && (await done())) return times;
    await page.waitForTimeout(50);
  }
  throw new Error("the throw screen did not get there in two thirds of the test's timeout");
}

function summary(times: Map<number, number>): string {
  const all = [...times.values()];
  const mean = all.reduce((sum, ms) => sum + ms, 0) / Math.max(all.length, 1);
  return `${all.length} frames, mean ${mean.toFixed(1)} ms, longest ${Math.max(...all).toFixed(1)} ms`;
}

/** Presses a control once it is on, without waiting for rest; on a phone it opens the sheet first if the control is in it. */
async function tapNow(page: Page, name: string, testInfo: TestInfo) {
  if (!(await state(page)).controls[name] && testInfo.project.use.hasTouch && !(await state(page)).sheetOpen) {
    await press(page, "sheet-grip", testInfo);
  }
  await untilOn(page, name);
  const rect = (await state(page)).controls[name];
  expect(rect, `control ${name} is on screen`).toBeTruthy();
  const [x, y] = [rect.x + rect.width / 2, rect.y + rect.height / 2];
  if (testInfo.project.use.hasTouch) await page.touchscreen.tap(x, y);
  else await page.mouse.click(x, y);
}

const landed = (page: Page) => async () => (await thrown(page)).phase === "landed";

test("paper that bends flies bent, and Throw again repeats the throw stiff @software", async ({ page }, testInfo) => {
  const problems = await open(page);
  await press(page, "plane-classic_dart", testInfo);
  // Entering works out the stiffness, then the bending model, then the
  // mark of stiff paper, in the frames that follow; then the program sleeps.
  const entering = await drawTimesUntil(
    page,
    () => tapNow(page, "gallery-throw", testInfo),
    async () => {
      const now = await state(page);
      return now.step === "throw" && now.wakeAfter === null;
    },
  );
  await settle(page);
  testInfo.annotations.push({ type: "entering, switch off", description: summary(entering) });

  await tapNow(page, "throw-exact", testInfo);
  await settle(page);
  // "Paper bends" stands in the section "Simulation", which is closed at
  // the start and stays open once opened.
  await tapNow(page, "throw-simulation", testInfo);
  await settle(page);
  // The bending model is there since entering; switching on scans for the
  // mark "can fold up" of bending paper in the frames that follow, then the
  // program sleeps again.
  const switching = await drawTimesUntil(
    page,
    () => tapNow(page, "throw-bends", testInfo),
    async () => (await state(page)).wakeAfter === null,
  );
  await settle(page);
  testInfo.annotations.push({ type: "switching on", description: summary(switching) });

  const bending = await drawTimesUntil(page, () => tapNow(page, "throw", testInfo), landed(page));
  const card = await thrown(page);
  const flown = `${card.flight?.seconds.toFixed(2)} s of flight at ${card.flight?.speed} m/s`;
  testInfo.annotations.push({ type: "bending flight", description: `${summary(bending)}; ${flown}` });
  expect(card.paper, "the flight flew bending paper").toBe("bending");
  expect(card.flight?.bent, "and bent").toBeGreaterThan(0.5);
  expect(card.release, "it left the hand bent in the balance of the air (D61)").toBe("balanced");
  await settle(page);

  // Off again: "Repeat the throw" throws the same values with stiff paper.
  await tapNow(page, "throw-bends", testInfo);
  await settle(page);
  const throwAgain = async () => {
    await tapNow(page, "throw-repeat", testInfo);
    // The card of the last throw goes before the next one lands.
    await expect.poll(async () => (await thrown(page)).phase).not.toBe("landed");
  };
  const stiff = await drawTimesUntil(page, throwAgain, landed(page));
  const again = await thrown(page);
  const stiffFlown = `${again.flight?.seconds.toFixed(2)} s of flight`;
  testInfo.annotations.push({ type: "stiff flight", description: `${summary(stiff)}; ${stiffFlown}` });
  expect(again.paper, "the repeat flew stiff paper").toBe("stiff");
  expect(again.flight?.bent ?? null, "which does not bend").toBeNull();
  expect(again.flight?.speed, "the same speed, error of the arm included").toBe(card.flight?.speed);
  for (const note of testInfo.annotations) console.log(`${testInfo.project.name}: ${note.type}: ${note.description}`);
  expect(problems).toEqual([]);
});

/**
 * What the scan for the mark "can fold up" of The Stable costs in the
 * browser (D77), the gallery's longest: seconds and frames from entering the
 * Throw step until the program sleeps with the mark on the speed slider, and
 * the longest frame meanwhile. Measures; runs only with PAPERPLANE_MEASURE=1:
 *
 * ```sh
 * PAPERPLANE_MEASURE=1 pnpm exec playwright test --project=chromium-webgl2 -g "The Stable"
 * ```
 */
test("The Stable's mark can fold up costs the browser this much", async ({ page }, testInfo) => {
  test.skip(!process.env.PAPERPLANE_MEASURE, "measures for D77; run by hand");
  test.setTimeout(900_000);
  const problems = await open(page);
  await press(page, "plane-the_stable", testInfo);
  const start = Date.now();
  const scan = await drawTimesUntil(
    page,
    async () => {
      await tapNow(page, "gallery-throw", testInfo);
      await expect.poll(async () => (await state(page)).step).toBe("throw");
      await tapNow(page, "throw-exact", testInfo);
    },
    async () => (await state(page)).wakeAfter === null,
  );
  const seconds = (Date.now() - start) / 1000;
  const marks = Object.keys((await state(page)).controls).filter((name) => name.startsWith("throw-speed-mark"));
  testInfo.annotations.push({ type: "The Stable's mark", description: `${seconds.toFixed(1)} s, ${summary(scan)}` });
  for (const note of testInfo.annotations) console.log(`${testInfo.project.name}: ${note.type}: ${note.description}`);
  expect(marks.length, "the slider shows the mark").toBeGreaterThan(0);
  expect(problems).toEqual([]);
});
