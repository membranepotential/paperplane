import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { defineConfig, devices } from "@playwright/test";

/**
 * A port from the environment. Every checkout that runs these tests at the same
 * time needs its own two ports; `tools/agent-env` sets them per build slot.
 */
function port(variable: string, fallback: number): number {
  const text = process.env[variable];
  if (text === undefined || text === "") return fallback;
  const value = Number(text);
  if (!Number.isInteger(value) || value < 1024 || value > 65535) {
    throw new Error(`${variable} must be a port from 1024 to 65535, got "${text}"`);
  }
  return value;
}

/** Port of the static server that serves `static/`. */
const PORT = port("PROBE_PORT", 4173);
/** Port of the static server that serves the web build in `../dist` (`trunk build --release`). */
export const APP_PORT = port("APP_PORT", 4174);
/**
 * Whether the web build exists. Its server starts only then, so the tests that
 * need no app (the WebGPU probe, the shader check) run without a web build.
 */
export const HAS_WEB_BUILD = existsSync(fileURLToPath(new URL("../dist/index.html", import.meta.url)));

/**
 * What a profile promises: the graphics API the program must end up on, and
 * whether it draws on a graphics card or, on purpose, in software. The tests
 * read it as `testInfo.project.metadata` and fail when the browser breaks the
 * promise (`tests/gpu.spec.ts`).
 */
export type Profile = { backend: "webgpu" | "webgl2"; adapter: "gpu" | "software" };

/**
 * Firefox ships WebGPU on Linux behind two settings. The first switches it on,
 * the second accepts GPU drivers that Firefox has not approved yet.
 */
const firefoxWebGpuPrefs = {
  "dom.webgpu.enabled": true,
  "gfx.webgpu.ignore-blocklist": true,
};

/**
 * Headless Chromium draws WebGL with SwiftShader, on the processor, unless
 * ANGLE is told to use Vulkan; then it draws on the graphics card that
 * Vulkan offers. Measured on Linux with an NVIDIA GTX 1650 (see the README).
 */
const chromiumGpu = ["--use-angle=vulkan"];
/**
 * WebGPU on the graphics card in headless Chromium on Linux: WebGPU is behind
 * a flag there, and needs Chromium's own Vulkan. `VulkanFromANGLE` lets
 * Chromium share its Vulkan with ANGLE; without it WebGL is gone.
 */
const chromiumWebGpu = [...chromiumGpu, "--enable-features=Vulkan,VulkanFromANGLE", "--enable-unsafe-webgpu"];

/**
 * Timeouts per test. Each is an upper bound for a loaded machine, never a
 * wait: tests poll until the program is done. Software rendering draws
 * a frame of the program in about a second when other work shares the CPU.
 */
const GPU_TIMEOUT = 90_000;
// Software rendering: the first visit of the Throw step draws until the
// scan for the mark "can fold up" is done (D77). Measured on 2026-12-11
// with the software profile running alone (load average 5 to 21): 150 to
// 153 frames, 65.8 to 91.9 s, at most 0.61 s a frame. `settle` waits a
// third of this, 140 s: that wait with half again as margin. The longest
// test took 4.0 min. Beside the GPU profiles a frame took about 0.93 s and
// the wait ran out, so `tools/check` runs this profile after them, alone.
const SOFTWARE_TIMEOUT = 420_000;

export default defineConfig({
  testDir: "tests",
  fullyParallel: true,
  // Every browser of the app tests starts a GPU process and a renderer; more
  // than four at a time only queue for the CPU on a loaded machine.
  workers: 4,
  reporter: [["list"]],
  use: {
    baseURL: `http://localhost:${PORT}`,
    trace: "retain-on-failure",
    screenshot: "only-on-failure",
  },
  webServer: [
    {
      command: `python3 -m http.server ${PORT} --directory static`,
      url: `http://localhost:${PORT}/probe.html`,
      reuseExistingServer: true,
      stdout: "ignore",
      stderr: "ignore",
    },
    ...(HAS_WEB_BUILD
      ? [
          {
            command: `python3 -m http.server ${APP_PORT} --directory ../dist`,
            url: `http://localhost:${APP_PORT}/index.html`,
            reuseExistingServer: true,
            stdout: "ignore" as const,
            stderr: "ignore" as const,
          },
        ]
      : []),
  ],
  projects: [
    {
      // On purpose without the graphics card: Chromium as Playwright starts
      // it draws with SwiftShader on the processor, as a machine without a
      // usable GPU does. The program must still start, warn the player and
      // work; only the tests tagged @software run here, one at a time.
      // `tools/check` runs it after the other profiles, not beside them
      // (see SOFTWARE_TIMEOUT).
      name: "chromium-software",
      timeout: SOFTWARE_TIMEOUT,
      grep: /@software/,
      workers: 1,
      metadata: { backend: "webgl2", adapter: "software" } satisfies Profile,
      use: { ...devices["Desktop Chrome"] },
    },
    {
      // WebGPU on the graphics card. The main browser target on Linux. One at
      // a time: of several Firefox started together, some get no WebGPU
      // adapter (measured 2026-12-09: 3 to 6 of 10 tests fail with 4 workers,
      // none with 1; also on a bare page without the program).
      name: "firefox-webgpu",
      timeout: GPU_TIMEOUT,
      workers: 1,
      metadata: { backend: "webgpu", adapter: "gpu" } satisfies Profile,
      use: { ...devices["Desktop Firefox"], launchOptions: { firefoxUserPrefs: firefoxWebGpuPrefs } },
    },
    {
      // Chromium without WebGPU: the program's WebGL2 path, on the graphics card.
      name: "chromium-webgl2",
      timeout: GPU_TIMEOUT,
      metadata: { backend: "webgl2", adapter: "gpu" } satisfies Profile,
      use: { ...devices["Desktop Chrome"], launchOptions: { args: chromiumGpu } },
    },
    {
      // Chromium with WebGPU on the graphics card. Its WGSL compiler checks every shader too.
      name: "chromium-webgpu",
      timeout: GPU_TIMEOUT,
      metadata: { backend: "webgpu", adapter: "gpu" } satisfies Profile,
      use: { ...devices["Desktop Chrome"], launchOptions: { args: chromiumWebGpu } },
    },
    {
      // A phone: small screen, touch input, WebGL2 on the graphics card.
      name: "phone",
      timeout: GPU_TIMEOUT,
      metadata: { backend: "webgl2", adapter: "gpu" } satisfies Profile,
      use: { ...devices["Pixel 7"], launchOptions: { args: chromiumGpu } },
    },
  ],
});
