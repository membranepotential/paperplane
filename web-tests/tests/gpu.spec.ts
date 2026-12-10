import { expect, test, type Page } from "@playwright/test";
import { open, openDart, press, profile, settle, state, type AppState } from "./app";

/** What `static/probe.html` reports about the browser. */
type Probe = {
  error?: string;
  webgpu?:
    | { available: false; reason: string }
    | {
        available: true;
        pixel: number[];
        vendor: string;
        architecture: string;
        description: string;
        fallback: boolean | null;
      };
  webgl2: { available: false } | { available: true; renderer: string };
};

/** Names of renderers that draw on the processor. */
const SOFTWARE = /swiftshader|llvmpipe|lavapipe|softpipe|basic render/i;

async function probe(page: Page): Promise<Probe> {
  await page.goto("/probe.html");
  const handle = await page.waitForFunction(() => (window as unknown as { probe?: Probe }).probe);
  return (await handle.jsonValue()) as Probe;
}

/**
 * Fails when the browser draws on another adapter than the profile promises:
 * the graphics card where it says GPU, the processor where it says software.
 * Checked twice: on a bare page, and as the program itself reports it.
 */
test("the browser and the program draw on the adapter the profile promises", { tag: "@software" }, async ({
  page,
}, testInfo) => {
  const promised = profile(testInfo);
  const offered = await probe(page);
  console.log(`${testInfo.project.name} probe: ${JSON.stringify(offered)}`);
  if (promised.backend === "webgpu") {
    expect(offered.webgpu?.available, "the browser offers WebGPU").toBe(true);
    if (offered.webgpu?.available) {
      const software = offered.webgpu.fallback === true || SOFTWARE.test(offered.webgpu.architecture);
      expect(software, `WebGPU adapter ${JSON.stringify(offered.webgpu)}`).toBe(promised.adapter === "software");
    }
  } else {
    expect(offered.webgl2.available, "the browser offers WebGL2").toBe(true);
    if (offered.webgl2.available) {
      const software = SOFTWARE.test(offered.webgl2.renderer);
      expect(software, `WebGL2 renderer ${offered.webgl2.renderer}`).toBe(promised.adapter === "software");
    }
  }

  const problems = await open(page);
  const app = await state(page);
  console.log(`${testInfo.project.name} program: ${app.backend} on "${app.adapter}", software: ${app.software}`);
  expect(app.backend).toBe(promised.backend);
  expect(app.software, `the program draws on "${app.adapter}"`).toBe(promised.adapter === "software");
  expect(app.softwareWarning, "the warning shows exactly for a software renderer").toBe(promised.adapter === "software");
  // Firefox masks the WebGL renderer, so only Chromium's names are known.
  if (testInfo.project.name.startsWith("chromium") || testInfo.project.name === "phone") {
    expect(app.adapter, "the program names its adapter").not.toBe("");
  }
  if (app.softwareWarning) {
    await press(page, "software-warning-dismiss", testInfo);
    await expect.poll(async () => (await state(page)).softwareWarning).toBe(false);
    expect((await state(page)).controls["software-warning"]).toBeUndefined();
  }
  expect(problems).toEqual([]);
});

/**
 * Records how long the two slow starts take in the browser: the first frame
 * of the gallery, which folds and shapes every plane, and the first frame
 * of the Throw step, which prepares the flight. Prints the times and
 * asserts nothing about them: they depend on the machine.
 */
test("the time of the two slow starts is recorded", { tag: "@software" }, async ({ page }, testInfo) => {
  const problems = await open(page);
  // The time of frame `number`, if the program still remembers it.
  const timeOf = (app: AppState, number: number): number | undefined =>
    app.frameTimes[app.frameTimes.length - 1 - (app.frames - number)];
  const gallery = timeOf(await state(page), 1);
  await press(page, "plane-classic_dart", testInfo);
  await press(page, "gallery-fold", testInfo);
  await expect.poll(async () => (await state(page)).step).toBe("fold");
  await settle(page);
  // The program works the plane out for flight while the player rests, 0.3 s
  // after the last input: one of the frames before the click did that.
  const rested = await state(page);
  const before = rested.frames;
  const resting = rested.frameTimes.length ? Math.max(...rested.frameTimes) : undefined;
  await press(page, "step-throw", testInfo);
  await expect.poll(async () => (await state(page)).step).toBe("throw");
  const after = await state(page);
  const entering = Array.from({ length: after.frames - before }, (_, index) => timeOf(after, before + 1 + index));
  const known = entering.filter((time): time is number => time !== undefined);
  const ms = (time: number | undefined) => (time === undefined ? "not on record" : `${time.toFixed(1)} ms`);
  const line =
    `first frame of the gallery ${ms(gallery)}, ` +
    `longest of the ${rested.frameTimes.length} frames before the click (the plane is worked out in them) ${ms(resting)}, ` +
    `longest frame while Throw opens ${ms(known.length ? Math.max(...known) : undefined)}`;
  console.log(`start times ${testInfo.project.name} (${after.backend} on "${after.adapter}"): ${line}`);
  testInfo.annotations.push({ type: "start times", description: line });
  expect(problems).toEqual([]);
});

/** On the graphics card, a mean draw of the program above this is a fault, not a slow machine. */
const GPU_FRAME_LIMIT_MS = 250;
/** Frames drawn per step before the mean is read: the mean covers the last 30. */
const MEASURED_FRAMES = 30;

/**
 * Records the program's own draw time per step, as `window.paperplane.frameTime`
 * reports it: the core's frame and the renderer's commands, without the GPU's
 * work. Beside it the report line gives the period at which the driven frames
 * reach the screen, which includes the browser's and the GPU's work and is
 * capped by the browser's 60 frames per second. Only the GPU profiles get an
 * upper bound, on the draw time, and a generous one, because the machine may
 * be loaded.
 */
test("the draw time of each step is recorded", { tag: "@software" }, async ({ page }, testInfo) => {
  const problems = await openDart(page, testInfo);
  const times: Record<string, number> = {};
  const periods: Record<string, number> = {};
  for (const step of ["fold", "shape", "throw"] as const) {
    await press(page, `step-${step}`, testInfo);
    await expect.poll(async () => (await state(page)).step).toBe(step);
    // Each pointer move onto the top bar's corner makes the program draw one
    // frame of the step as it is, in the browser's next animation frame.
    periods[step] = await page.evaluate(async (count) => {
      const canvas = document.getElementById("paperplane") as HTMLCanvasElement;
      const start = performance.now();
      for (let frame = 0; frame < count; frame++) {
        const move = { clientX: 1 + (frame % 2), clientY: 1, bubbles: true, pointerType: "mouse", isPrimary: true };
        canvas.dispatchEvent(new PointerEvent("pointermove", move));
        await new Promise((next) => requestAnimationFrame(next));
      }
      return (performance.now() - start) / count;
    }, MEASURED_FRAMES);
    await settle(page);
    const { frameTime } = await state(page);
    expect(frameTime, `a draw time for ${step}`).not.toBeNull();
    times[step] = frameTime!;
  }
  const app = await state(page);
  const line = Object.entries(times)
    .map(([step, ms]) => `${step} ${ms.toFixed(1)} ms (a frame every ${periods[step].toFixed(0)} ms)`)
    .join(", ");
  console.log(`draw time ${testInfo.project.name} (${app.backend} on "${app.adapter}"): ${line}`);
  testInfo.annotations.push({ type: "draw time", description: line });
  if (profile(testInfo).adapter === "gpu") {
    for (const [step, ms] of Object.entries(times)) {
      expect(ms, `the draw of ${step} on the graphics card`).toBeLessThan(GPU_FRAME_LIMIT_MS);
    }
  }
  expect(problems).toEqual([]);
});
