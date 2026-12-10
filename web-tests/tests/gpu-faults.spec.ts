/**
 * The program goes on when the browser takes the GPU away: WebGL loses its
 * context and gets it back, a WebGPU device is lost. While it is gone the
 * page says that the program reconnects; then the program connects anew
 * (`crates/paper-app/src/window.rs`), keeps the plane and the step the
 * player was in, and draws a picture again.
 */
import { expect, test } from "@playwright/test";
import { openDart, pixels, profile, redraw, settle, state } from "./app";

test("a lost WebGL context comes back and the program draws on", async ({ page }, testInfo) => {
  test.skip(profile(testInfo).backend !== "webgl2", "WebGL only");
  const problems = await openDart(page, testInfo);
  const before = await state(page);
  await page.evaluate(() => {
    const canvas = document.getElementById("paperplane") as HTMLCanvasElement;
    const lose = canvas.getContext("webgl2")!.getExtension("WEBGL_lose_context")!;
    (window as unknown as { lose: WEBGL_lose_context }).lose = lose;
    lose.loseContext();
  });
  await expect(page.locator("#status")).toHaveText("Reconnecting to the graphics card…");
  await page.evaluate(() => (window as unknown as { lose: WEBGL_lose_context }).lose.restoreContext());
  await expect(page.locator("#status")).toBeHidden();
  await expect.poll(async () => (await state(page)).frames).toBeGreaterThan(before.frames);
  await settle(page);
  const after = await state(page);
  expect(after.step, "the program kept the step").toBe("fold");
  expect(after.frameCauses.some((line) => line.includes("connected")), after.frameCauses.join("\n")).toBe(true);
  const shown = await pixels(page, after.controls.view);
  expect(shown.spread, "the view shows a picture again, not one colour").toBeGreaterThan(8);
  expect(problems).toEqual([]);
});

test("a lost WebGPU device is replaced and the program draws on", async ({ page }, testInfo) => {
  test.skip(profile(testInfo).backend !== "webgpu", "WebGPU only");
  const problems = await openDart(page, testInfo);
  const before = await state(page);
  // The test interface destroys the device before the next frame, as a
  // driver reset does.
  await page.evaluate(() => (window as unknown as { paperplane: { loseDevice(): void } }).paperplane.loseDevice());
  await redraw(page);
  await expect.poll(async () => (await state(page)).frameCauses.some((line) => line.includes("connected"))).toBe(true);
  await settle(page);
  const after = await state(page);
  expect(after.frames).toBeGreaterThan(before.frames);
  expect(after.step, "the program kept the step").toBe("fold");
  const shown = await pixels(page, after.controls.view);
  expect(shown.spread, "the view shows a picture again, not one colour").toBeGreaterThan(8);
  expect(problems).toEqual([]);
});
