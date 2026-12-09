import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test } from "@playwright/test";

/**
 * Compiles every shader with Chromium's WGSL compiler (Tint), which follows
 * the WGSL specification more strictly than naga: `a * b ^ c` compiled in
 * wgpu but not in Chrome. Needs WebGPU but no graphics card: where the
 * `chromium-webgpu` profile finds none, Chromium compiles on its software
 * adapter.
 */

const repository = fileURLToPath(new URL("../..", import.meta.url));

/** Must match `MARKER` in `crates/paper-render/src/shader.rs`. */
const MARKER = "// linked from shaders/";

/** Where line `lineNum` of a linked shader comes from: its file and line. */
function origin(wgsl: string, lineNum: number): string {
  const lines = wgsl.split("\n");
  for (let index = Math.min(lineNum, lines.length) - 1; index >= 0; index--) {
    if (lines[index].startsWith(MARKER)) {
      return `shaders/${lines[index].slice(MARKER.length)}:${lineNum - 1 - index}`;
    }
  }
  return `linked line ${lineNum}`;
}

test("Chromium compiles every shader without errors or warnings", async ({ page }, testInfo) => {
  test.skip(testInfo.project.name !== "chromium-webgpu", "needs Chromium with WebGPU switched on");
  // The first run may compile the Rust example.
  test.setTimeout(10 * 60_000);

  // The renderer's own linker writes the shaders, so this test sees exactly
  // what the renderer compiles.
  const folder = testInfo.outputPath("linked");
  execFileSync("cargo", ["run", "--quiet", "-p", "paper-render", "--example", "write_shaders", "--", folder], {
    cwd: repository,
    stdio: "inherit",
  });
  const sources = readdirSync(folder).map((file) => ({
    name: file.replace(/\.wgsl$/, ""),
    wgsl: readFileSync(`${folder}/${file}`, "utf8"),
  }));
  expect(sources.length, "the example wrote no shaders").toBeGreaterThan(0);

  // Any page on the test server will do: WebGPU needs a secure context.
  await page.route("**/shader-check.html", (route) =>
    route.fulfill({ contentType: "text/html", body: "<!doctype html><title>shader check</title>" }),
  );
  await page.goto("/shader-check.html");
  const results = await page.evaluate(async (sources) => {
    const adapter = await navigator.gpu?.requestAdapter();
    if (!adapter) return null;
    const device = await adapter.requestDevice();
    return Promise.all(
      sources.map(async ({ name, wgsl }) => {
        const info = await device.createShaderModule({ label: name, code: wgsl }).getCompilationInfo();
        const messages = info.messages.map(({ type, lineNum, linePos, message }) => ({ type, lineNum, linePos, message }));
        return { name, messages };
      }),
    );
  }, sources);
  expect(results, "Chromium offers no WebGPU adapter, not even its software one").not.toBeNull();

  const findings = (results ?? []).flatMap(({ name, messages }) => {
    const wgsl = sources.find((source) => source.name === name)?.wgsl ?? "";
    return messages
      .filter((message) => message.type === "error" || message.type === "warning")
      .map((message) => `${name} shader, ${origin(wgsl, message.lineNum)}:${message.linePos}: ${message.type}: ${message.message}`);
  });
  expect(findings, findings.join("\n")).toEqual([]);
});
