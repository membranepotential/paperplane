/**
 * The plane gallery in the browser: the pictures of its cards and of a
 * plane's page are drawn by the renderer into textures (`SceneTexture`),
 * which must work on WebGPU and on WebGL2.
 */
import { expect, test } from "@playwright/test";
import { open, pixels, press, saveScreenshot, settle, state, type Rect } from "./app";

/** Height of a card's picture in CSS pixels (`theme::PLANE_CARD_PICTURE`). */
const CARD_PICTURE = 140;
/** Brightness of the paper the interface stands on; a picture that is not drawn shows the graph paper on it. */
const PAPER_LUMA = 235;

/** The inside of a card's picture, away from its border. */
function cardPicture(card: Rect) {
  return { x: card.x + 6, y: card.y + 6, width: card.width - 12, height: CARD_PICTURE - 12 };
}

function mean(values: number[]) {
  return values.reduce((a, b) => a + b, 0) / values.length;
}

test("the gallery's cards and a plane's page show pictures of the planes", async ({ page }, testInfo) => {
  const problems = await open(page);
  await settle(page);
  const { controls } = await state(page);
  // The two darts: in the first rows of the grid in every layout.
  for (const name of ["plane-classic_dart", "plane-heavy_nosed"]) {
    const card = controls[name];
    expect(card, `${name} is on screen`).toBeTruthy();
    const shown = await pixels(page, cardPicture(card));
    expect(shown.spread, `${name}: a picture, not one colour`).toBeGreaterThan(8);
    expect(mean(shown.luma), `${name}: the hall's floor, not the placeholder`).toBeLessThan(PAPER_LUMA - 40);
  }
  await saveScreenshot(page, `${testInfo.project.name}-gallery-cards`);

  await press(page, "plane-classic_dart", testInfo);
  const app = await state(page);
  expect(app.step, "the page of a plane is part of the gallery").toBeNull();
  const view = app.controls["gallery-view"];
  expect(view, "the large picture is registered").toBeTruthy();
  const shown = await pixels(page, { x: view.x + 6, y: view.y + 6, width: view.width - 12, height: view.height - 12 });
  expect(shown.spread, "the large picture shows the plane").toBeGreaterThan(8);
  expect(mean(shown.luma)).toBeLessThan(PAPER_LUMA - 40);
  await saveScreenshot(page, `${testInfo.project.name}-gallery-plane`);
  expect(problems).toEqual([]);
});

test("the gallery opens a plane's page and throws it", { tag: "@software" }, async ({ page }, testInfo) => {
  const problems = await open(page);
  await press(page, "plane-classic_dart", testInfo);
  expect((await state(page)).controls["gallery-throw"], "the page offers to throw the plane").toBeTruthy();
  await press(page, "gallery-back", testInfo);
  expect((await state(page)).controls["plane-classic_dart"], "back on the grid").toBeTruthy();
  await press(page, "plane-classic_dart", testInfo);
  await press(page, "gallery-throw", testInfo);
  await expect.poll(async () => (await state(page)).step).toBe("throw");
  expect(problems).toEqual([]);
});
