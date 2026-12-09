import { existsSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { defineConfig, devices } from "@playwright/test";

/** Port of the static server that serves `static/`. */
const PORT = 4173;
/** Port of the static server that serves the web build in `../dist` (`trunk build --release`). */
export const APP_PORT = 4174;
/**
 * Whether the web build exists. Its server starts only then, so the tests that
 * need no app (the WebGPU probe, the shader check) run without a web build.
 */
export const HAS_WEB_BUILD = existsSync(fileURLToPath(new URL("../dist/index.html", import.meta.url)));

/**
 * Firefox ships WebGPU on Linux behind two settings. The first switches it on,
 * the second accepts GPU drivers that Firefox has not approved yet.
 */
const firefoxWebGpuPrefs = {
  "dom.webgpu.enabled": true,
  "gfx.webgpu.ignore-blocklist": true,
};

export default defineConfig({
  testDir: "tests",
  fullyParallel: true,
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
    },
    ...(HAS_WEB_BUILD
      ? [
          {
            command: `python3 -m http.server ${APP_PORT} --directory ../dist`,
            url: `http://localhost:${APP_PORT}/index.html`,
            reuseExistingServer: true,
          },
        ]
      : []),
  ],
  projects: [
    {
      // WebGPU on the real GPU. The main browser target on Linux.
      name: "firefox-webgpu",
      use: { ...devices["Desktop Firefox"], launchOptions: { firefoxUserPrefs: firefoxWebGpuPrefs } },
    },
    {
      // Chromium as Playwright starts it: the path that must fall back to WebGL2.
      name: "chromium-default",
      use: { ...devices["Desktop Chrome"] },
    },
    {
      // Chromium with WebGPU on the real GPU, as in a browser started with these flags.
      name: "chromium-webgpu",
      use: {
        ...devices["Desktop Chrome"],
        launchOptions: { args: ["--enable-unsafe-webgpu", "--enable-features=Vulkan"] },
      },
    },
    {
      // A phone: small screen, touch input.
      name: "phone",
      use: { ...devices["Pixel 7"] },
    },
  ],
});
