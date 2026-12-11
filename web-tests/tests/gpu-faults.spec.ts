/**
 * The program goes on when the browser takes the GPU away: WebGL loses its
 * context and gets it back, a WebGPU device is lost. While it is gone the
 * page says that the program reconnects; then the program connects anew
 * (`crates/paper-app/src/window/gpu.rs`), keeps the plane and the step the
 * player was in, and draws a picture again. It needs no input for that:
 * the loss itself wakes it.
 */
import { expect, test, type Page } from "@playwright/test";
import { openDart, pixels, profile, settle, state } from "./app";

/** Waits until the program has connected anew and draws the Fold step's picture again. */
async function drawsAgain(page: Page, problems: string[]) {
  await expect.poll(async () => (await state(page)).frameCauses.some((line) => line.includes("connected"))).toBe(true);
  await expect(page.locator("#status")).toBeHidden();
  await settle(page);
  const after = await state(page);
  expect(after.step, "the program kept the step").toBe("fold");
  const shown = await pixels(page, after.controls.view);
  expect(shown.spread, "the view shows a picture again, not one colour").toBeGreaterThan(8);
  expect(problems).toEqual([]);
}

test("a lost WebGL context comes back and the program draws on", async ({ page }, testInfo) => {
  test.skip(profile(testInfo).backend !== "webgl2", "WebGL only");
  const problems = await openDart(page, testInfo);
  await page.evaluate(() => {
    const canvas = document.getElementById("paperplane") as HTMLCanvasElement;
    const lose = canvas.getContext("webgl2")!.getExtension("WEBGL_lose_context")!;
    (window as unknown as { lose: WEBGL_lose_context }).lose = lose;
    lose.loseContext();
  });
  await expect(page.locator("#status")).toHaveText("Reconnecting to the graphics card…");
  await page.evaluate(() => (window as unknown as { lose: WEBGL_lose_context }).lose.restoreContext());
  await drawsAgain(page, problems);
});

/**
 * Review R5: a context given back before the program's next frame. The
 * program drew with the objects of the lost context then, and WebGL warned
 * of each one ("object does not belong to this context").
 */
test("a WebGL context given back before the next frame is drawn with new objects only", async ({ page }, testInfo) => {
  test.skip(profile(testInfo).backend !== "webgl2", "WebGL only");
  const problems = await openDart(page, testInfo);
  await page.evaluate(() => {
    const canvas = document.getElementById("paperplane") as HTMLCanvasElement;
    const lose = canvas.getContext("webgl2")!.getExtension("WEBGL_lose_context")!;
    canvas.addEventListener("webglcontextlost", () => setTimeout(() => lose.restoreContext(), 0), { once: true });
    lose.loseContext();
  });
  await drawsAgain(page, problems);
});

test("a lost WebGPU device is replaced and the program draws on", async ({ page }, testInfo) => {
  test.skip(profile(testInfo).backend !== "webgpu", "WebGPU only");
  const problems = await openDart(page, testInfo);
  // The test interface destroys the device outside a frame, as a driver
  // reset does. No input follows: the loss wakes the program.
  await page.evaluate(() => (window as unknown as { paperplane: { loseDevice(): void } }).paperplane.loseDevice());
  await drawsAgain(page, problems);
});

/** A WebGPU device as far as these tests touch it. */
type Device = { destroy(): void };

/**
 * Review R5: a device lost while the program sleeps, destroyed by the page
 * itself, past the program. Nothing happened until the next input: no
 * frame, no "Reconnecting…".
 */
test("a WebGPU device lost while the program sleeps is replaced without input", async ({ page }, testInfo) => {
  test.skip(profile(testInfo).backend !== "webgpu", "WebGPU only");
  // Keeps every device the page opens, for the test to destroy.
  await page.addInitScript(() => {
    const devices: Device[] = [];
    (window as unknown as { devices: Device[] }).devices = devices;
    type Adapter = { requestDevice(...args: unknown[]): Promise<Device> };
    const adapter = (globalThis as unknown as { GPUAdapter?: { prototype: Adapter } }).GPUAdapter;
    if (!adapter) return;
    const request = adapter.prototype.requestDevice;
    adapter.prototype.requestDevice = async function (this: Adapter, ...args: unknown[]) {
      const device = await request.apply(this, args);
      devices.push(device);
      return device;
    };
  });
  const problems = await openDart(page, testInfo);
  // After a plane opened the program wakes itself once more, to keep the
  // plane in work (`storage/keeping.rs`). It sleeps once no frame is due.
  await expect.poll(async () => (await state(page)).wakeAfter, { message: "the program sleeps" }).toBeNull();
  const asleep = await state(page);
  await page.evaluate(() => (window as unknown as { devices: Device[] }).devices.at(-1)!.destroy());
  await drawsAgain(page, problems);
  expect((await state(page)).frames).toBeGreaterThan(asleep.frames);
});
