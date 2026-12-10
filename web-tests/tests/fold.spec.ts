import { expect, test, type Page, type TestInfo } from "@playwright/test";
import { open, press, settle, state } from "./app";

type Point = { x: number; y: number };

/**
 * Drags from `from` to `to` in a few moves, with a finger on a phone and the
 * mouse elsewhere. The program draws after each event, as it does for a
 * hand. Playwright has no finger drag of its own; on the phone, which is a
 * Chromium, the touch events go through the browser's debugging protocol.
 */
async function drag(page: Page, testInfo: TestInfo, from: Point, to: Point) {
  const moves = 6;
  const path = Array.from({ length: moves }, (_, index) => ({
    x: from.x + ((to.x - from.x) * (index + 1)) / moves,
    y: from.y + ((to.y - from.y) * (index + 1)) / moves,
  }));
  if (testInfo.project.use.hasTouch) {
    const browser = await page.context().newCDPSession(page);
    const touch = (type: "touchStart" | "touchMove" | "touchEnd", points: Point[]) =>
      browser.send("Input.dispatchTouchEvent", { type, touchPoints: points });
    await touch("touchStart", [from]);
    await settle(page);
    for (const point of path) {
      await touch("touchMove", [point]);
      await settle(page);
    }
    await touch("touchEnd", []);
  } else {
    await page.mouse.move(from.x, from.y);
    await settle(page);
    await page.mouse.down();
    await settle(page);
    for (const point of path) {
      await page.mouse.move(point.x, point.y);
      await settle(page);
    }
    await page.mouse.up();
  }
  await settle(page);
}

/** The rows of the step list that show, by their test names. */
async function stepRows(page: Page): Promise<string[]> {
  return Object.keys((await state(page)).controls).filter((name) => name.startsWith("fold-step-"));
}

/**
 * A player folds a blank sheet in the browser: opens it from the gallery,
 * drags the far left corner of the sheet onto the middle of the far edge,
 * and confirms the fold the program proposes. With "Mirror" on, as it is
 * at the start, the program folds the other side too. The fold is in the
 * step list afterwards and can be undone.
 */
test("a drag between two points of a blank sheet folds it on both sides", async ({ page }, testInfo) => {
  const problems = await open(page);
  await press(page, "plane-blank_sheet", testInfo);
  await press(page, "gallery-fold", testInfo);
  await expect.poll(async () => (await state(page)).step).toBe("fold");
  await settle(page);
  const phone = (await state(page)).layout === "narrow";
  // On a phone the step list is in the sheet.
  const showSteps = async () => {
    if (phone && !(await state(page)).sheetOpen) await press(page, "tab-steps", testInfo);
  };
  const hideSteps = async () => {
    if (phone && (await state(page)).sheetOpen) await press(page, "tab-steps", testInfo);
  };
  await showSteps();
  const rowsBefore = await stepRows(page);
  await hideSteps();

  const before = await state(page);
  expect(before.controls.undo.enabled, "nothing to undo yet").toBe(false);
  expect(before.controls["fold-commit"], "no fold is proposed yet").toBeUndefined();
  // The sheet lies with its far edge at the top of the view: the three
  // dots highest on screen are that edge's corners and its middle.
  const landmarks = before.marks.filter((mark) => mark.kind === "landmark");
  expect(landmarks.length, "the sheet shows its corners and the middles of its edges").toBeGreaterThanOrEqual(8);
  const farEdge = [...landmarks].sort((a, b) => a.y - b.y).slice(0, 3).sort((a, b) => a.x - b.x);
  const [corner, middle] = farEdge;
  expect(middle.x - corner.x, "the corner and the middle are apart").toBeGreaterThan(20);

  await drag(page, testInfo, corner, middle);
  const proposed = await state(page);
  expect(proposed.controls["fold-commit"], "the program proposes the fold").toBeTruthy();
  await press(page, "fold-commit", testInfo);

  await expect.poll(async () => (await state(page)).controls.undo.enabled, "the fold can be undone").toBe(true);
  await showSteps();
  const rows = await stepRows(page);
  expect(rows.length, `the step list grew: ${rows.join(", ")}`).toBeGreaterThan(rowsBefore.length);
  // Both sides are one row, which ends after the second step of the program.
  expect(rows, "the fold was made on both sides").toContain("fold-step-2");
  expect(problems).toEqual([]);
});
