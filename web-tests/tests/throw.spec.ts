/**
 * Throwing in the browser: a preset opens in the Throw step, a press on the
 * plane throws and a drag beside it throws nothing (D117), a drag of the
 * throw arrow's head and a tap on the plane throw (D118), a throw by aim and
 * hold flies and lands, the exact values throw a typed speed, and "Throw it
 * 20 times" runs to its end.
 *
 * Every test waits for the program's own state, `window.paperplane.throw`
 * (`ThrowStage::told` in `crates/paper-app/src/throw_stage/mod.rs`), never
 * for a time: a flight lasts as long as the flight model says.
 */
import { expect, test, type Page, type TestInfo } from "@playwright/test";
import { open, press, settle, state, untilOn, type ThrowState } from "./app";

/** Milliseconds a throw by aim and hold is held: a third of the charge gauge. */
const HOLD = 400;

/**
 * The surfaces a flight can hit ahead of the throw line, as the card names
 * them (`text::what_happened` in `crates/paper-app/src/throw_stage/text.rs`).
 */
const SURFACE = "(the far wall|a side wall|the roof|a beam under the roof)";

/**
 * The sentences the result card has for a flight that landed ahead of the
 * throw line (`text::sentence` and `text::what_happened`). A flight that
 * ends on a wall, the roof or a beam names it.
 */
const SENTENCES = [
  "Glided to the floor\\.",
  "Dived into the floor\\.",
  "Stalled, then recovered\\.",
  "Stalled and dropped\\.",
  "Stalled( twice| \\d+ times)\\.",
  "Looped( twice| \\d+ times)?\\.",
  "Tumbled( twice| \\d+ times)?\\.",
  "Rolled over to the (left|right)\\.",
  "Spiralled down to the (left|right)\\.",
  "Turned away to the (left|right)\\.",
].map((sentence) => new RegExp(`^${sentence}( It hit ${SURFACE}\\.)?$`)).concat([
  new RegExp(`^Hit ${SURFACE}\\.$`),
  /^Folded up as it left the hand\.$/,
  /^Folded up in the air \d+\.\d s after the release, at \d+\.\d m\/s\.$/,
]);

async function thrown(page: Page): Promise<ThrowState> {
  const told = (await state(page)).throw;
  expect(told, "the Throw step is open with a plane that flies").toBeTruthy();
  return told as ThrowState;
}

/** Waits until the throw screen is in `phase`, for at most two thirds of the test's timeout. */
async function reaches(page: Page, phase: ThrowState["phase"]) {
  const timeout = (test.info().timeout * 2) / 3;
  await expect.poll(async () => (await thrown(page)).phase, { timeout, message: `the throw screen reaches ${phase}` }).toBe(phase);
}

/** Opens the Classic dart's page in the gallery and "Throw it" there. */
async function openThrow(page: Page, testInfo: TestInfo): Promise<string[]> {
  const problems = await open(page);
  await press(page, "plane-classic_dart", testInfo);
  await press(page, "gallery-throw", testInfo);
  await expect.poll(async () => (await state(page)).step).toBe("throw");
  await settle(page);
  expect((await thrown(page)).phase).toBe("aiming");
  return problems;
}

/** Presses a control once it is on, without waiting for the program to rest: a flight follows. */
async function pressAndGo(page: Page, name: string, testInfo: TestInfo) {
  await untilOn(page, name);
  const rect = (await state(page)).controls[name];
  expect(rect, `control ${name} is on screen`).toBeTruthy();
  const [x, y] = [rect.x + rect.width / 2, rect.y + rect.height / 2];
  if (testInfo.project.use.hasTouch) await page.touchscreen.tap(x, y);
  else await page.mouse.click(x, y);
}

type Point = { x: number; y: number };

/** The middle of the control `name`, which must be on screen. */
async function middleOf(page: Page, name: string): Promise<Point> {
  const rect = (await state(page)).controls[name];
  expect(rect, `control ${name} is on screen`).toBeTruthy();
  return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };
}

/**
 * A press at `from` that moves to `to` in a few steps and lets go: with the
 * mouse, or with a finger through the browser's debugging protocol, as
 * Playwright has no touch that moves.
 */
async function dragFrom(page: Page, from: Point, to: Point, testInfo: TestInfo) {
  const steps = [0.25, 0.5, 0.75, 1].map((share) => ({ x: from.x + (to.x - from.x) * share, y: from.y + (to.y - from.y) * share }));
  if (testInfo.project.use.hasTouch) {
    const browser = await page.context().newCDPSession(page);
    await browser.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [from] });
    for (const at of steps) await browser.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [at] });
    await browser.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  } else {
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    for (const at of steps) await page.mouse.move(at.x, at.y);
    await page.mouse.up();
  }
  await settle(page);
}

/** What the result card must say of a flight that landed. */
async function expectACard(page: Page) {
  const { flight } = await thrown(page);
  expect(flight, "a flight landed").toBeTruthy();
  if (!flight) return;
  expect(flight.distance, "the card's distance").toBeGreaterThan(0);
  expect(flight.seconds, "the card's time").toBeGreaterThan(0);
  expect(
    SENTENCES.some((known) => known.test(flight.sentence)),
    `the card's sentence is one of the known ones: "${flight.sentence}"`,
  ).toBe(true);
  expect((await state(page)).controls["throw-again"], "the card offers the next throw").toBeTruthy();
}

test("a drag beside the plane throws nothing, and a drag of the arrow's head and a tap on the plane throw", async ({ page }, testInfo) => {
  const problems = await openThrow(page, testInfo);
  const view = (await state(page)).controls["view"];
  expect(view, "the hall is on screen").toBeTruthy();
  // High in the view, at its right: the hall beside the plane (D117).
  const beside = { x: view.x + view.width * 0.85, y: view.y + view.height * 0.3 };
  await dragFrom(page, beside, { x: beside.x - 60, y: beside.y + 20 }, testInfo);
  expect((await thrown(page)).phase, "a drag beside the plane turns the view and throws nothing").toBe("aiming");

  // The head of the arrow, dragged away from the plane: a stronger throw (D118).
  const plane = await middleOf(page, "throw-plane");
  const head = await middleOf(page, "throw-arrow-head");
  const away = (at: Point) => Math.hypot(at.x - plane.x, at.y - plane.y);
  await dragFrom(page, head, { x: head.x + (head.x - plane.x) * 0.5, y: head.y + (head.y - plane.y) * 0.5 }, testInfo);
  expect(away(await middleOf(page, "throw-arrow-head")), "the head follows the drag").toBeGreaterThan(away(head) + 5);
  expect((await thrown(page)).phase, "a drag of the arrow throws nothing").toBe("aiming");

  await pressAndGo(page, "throw-plane", testInfo);
  await reaches(page, "landed");
  await expectACard(page);
  expect(problems).toEqual([]);
});

test("a throw by aim and hold flies, lands, and the card says what happened", async ({ page }, testInfo) => {
  const problems = await openThrow(page, testInfo);
  // A press on the plane, held: it charges (D117).
  const aim = await middleOf(page, "throw-plane");

  // Press, hold a set time, let go: with the mouse, and with a finger on
  // the phone. Playwright has no touch that is held, so the finger goes
  // through the browser's debugging protocol.
  if (testInfo.project.use.hasTouch) {
    const browser = await page.context().newCDPSession(page);
    await browser.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [aim] });
    await reaches(page, "charging");
    await expect.poll(async () => (await state(page)).controls["charge-gauge"], { message: "the gauge shows while the finger holds" }).toBeTruthy();
    await page.waitForTimeout(HOLD);
    await browser.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
  } else {
    await page.mouse.move(aim.x, aim.y);
    await page.mouse.down();
    await reaches(page, "charging");
    await expect.poll(async () => (await state(page)).controls["charge-gauge"], { message: "the gauge shows while the button is down" }).toBeTruthy();
    await page.waitForTimeout(HOLD);
    await page.mouse.up();
  }

  await reaches(page, "landed");
  await expectACard(page);
  const { flight } = await thrown(page);
  // Holding fills the gauge from the gentlest toss (2 to 3 m/s) towards a
  // hard throw at the top speed, 25 m/s (`settings::FASTEST`); the error of
  // the arm changes the direction, not the speed.
  expect(flight?.speed, "the hold threw harder than the gentlest toss").toBeGreaterThan(3);
  expect(flight?.speed, "no faster than the top speed").toBeLessThanOrEqual(25);
  expect(problems).toEqual([]);
});

test("the exact values throw the speed that was typed", async ({ page }, testInfo) => {
  test.skip(Boolean(testInfo.project.use.hasTouch), "typing with keys: the desktop profiles");
  const problems = await openThrow(page, testInfo);
  await press(page, "throw-exact", testInfo);
  await press(page, "throw-speed-number", testInfo);
  // The field's text is selected when it opens, so typing replaces it.
  await page.keyboard.type("7.5");
  await page.keyboard.press("Enter");
  await settle(page);
  expect((await thrown(page)).phase, "typing into the field throws nothing").toBe("aiming");

  await pressAndGo(page, "throw", testInfo);
  await reaches(page, "landed");
  await expectACard(page);
  expect((await thrown(page)).flight?.speed, "exactly the typed speed").toBe(7.5);
  expect(problems).toEqual([]);
});

test("Throw it 20 times throws twenty and shows the result", async ({ page }, testInfo) => {
  const problems = await openThrow(page, testInfo);
  await pressAndGo(page, "throw-series", testInfo);
  await reaches(page, "series-done");
  // `series` counts the throws made, whether they landed or were stopped
  // in the air (`ThrowStage::told`).
  expect((await thrown(page)).series, "all twenty were thrown").toBe(20);
  expect((await state(page)).controls["throw-again"], "the card offers the next throw").toBeTruthy();
  expect(problems).toEqual([]);
});
