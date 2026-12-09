import { expect, test } from "@playwright/test";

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

test("report what the browser offers", { tag: "@software" }, async ({ page }, testInfo) => {
  await page.goto("/probe.html");
  const probe = await page.waitForFunction(() => (window as unknown as { probe?: Probe }).probe).then((h) => h.jsonValue());
  console.log(`${testInfo.project.name}: ${JSON.stringify(probe)}`);

  // Every target must offer at least one way to draw.
  expect(probe.webgl2.available || probe.webgpu?.available).toBeTruthy();

  if (testInfo.project.name === "firefox-webgpu") {
    expect(probe.error).toBeUndefined();
    expect(probe.webgpu?.available).toBe(true);
    if (probe.webgpu?.available) {
      // The cleared colour is (1, 0.5, 0, 1). Browsers round 0.5 to 127 or 128.
      const [r, g, b, a] = probe.webgpu.pixel;
      expect([r, b, a]).toEqual([255, 0, 255]);
      expect(Math.abs(g - 127.5)).toBeLessThanOrEqual(1);
      expect(probe.webgpu.fallback).not.toBe(true);
    }
  }
});
