# Research: technology

*Researched on 2026-12-09. Facts marked **unverified** come from one source only or from memory and must be checked before we rely on them.*

Back to the [docs index](../README.md).

Used by: [architecture](../architecture/README.md), [rendering, D15](../rendering/README.md#d15-forward-renderer-within-webgl2-limits).

| Fact | Source |
|---|---|
| wgpu: version 31.0.1 exists | docs.rs |
| egui-wgpu: version 0.35.0 exists. Each egui-wgpu release works with one wgpu major version only. | docs.rs |
| Local toolchain: rustc 1.95.0, target `wasm32-unknown-unknown` installed, wasm-pack installed, trunk not installed | Checked on this machine |
| WebGPU works in Chrome and Edge on Windows, macOS, ChromeOS and Android, in Safari 26, and in Firefox on Windows and ARM Macs | web.dev, November 2025 |
| WebGPU on Linux was still in progress in Chrome and Firefox in November 2025. Current state **unverified**. | web.dev |

Consequence: the web build needs a WebGL2 fallback, at least for Linux browsers. wgpu offers one.

*Note of 2026-12-10:* the build uses wgpu 30.0.2 (with naga and wgpu-types 30.0.2), egui and egui-wgpu 0.38.0, glam 0.34.3 and winit 0.30.13, as `Cargo.lock` pins them. The versions in the table above are what docs.rs listed on 2026-12-09, not what the build uses.

## WebGPU on this machine

Measured on 2026-12-09 on the development laptop (Intel UHD 630 and NVIDIA GTX 1650, X11) by a test page that ran a compute shader.

| Browser | Result |
|---|---|
| Firefox 161 | WebGPU works. Firefox reports no adapter details, so which GPU it uses is unconfirmed. Two settings were on in the profile: `dom.webgpu.enabled` and `gfx.webgpu.ignore-blocklist`. |
| Vivaldi 8.3 (Chromium 158), normal start | WebGPU is present, but every adapter is SwiftShader, a CPU fallback. |
| Vivaldi with `--enable-unsafe-webgpu --enable-features=Vulkan` | WebGPU on the real GPUs. |

A second measurement the same day: Firefox runs on the NVIDIA card only if the page requests the high-performance adapter. The default adapter is the Intel GPU, about 15 times slower in the test. Vivaldi's configuration now carries the two flags, so after a restart it uses the NVIDIA card by default.

Consequences: the web build requests the high-performance adapter. On Linux Chromium it must detect a fallback adapter and then prefer WebGL2 on the real GPU. It must not rely on adapter details in Firefox.

## Browsers for automated tests

Measured on 2026-12-09 with Playwright 1.65 and the probe page in `web-tests/`, all headless.

| Playwright browser | WebGPU | WebGL2 |
|---|---|---|
| Firefox 159, with the two WebGPU settings | Works and renders on a real GPU | Works |
| Chromium, default | No adapter | Works, on the SwiftShader CPU renderer |
| Chromium with `--enable-unsafe-webgpu --enable-features=Vulkan` | Only a fallback adapter (SwiftShader) | Works, on SwiftShader |
| Chromium as a phone (Pixel 7 profile, touch) | No adapter | Works, on SwiftShader |

Consequences: Firefox is the test browser for the WebGPU path. Chromium is the test browser for the WebGL2 path and for detecting a fallback adapter. Chromium tests run on the CPU, so they check correctness, not speed.

*As of 2026-12-11 ([request 39](../REQUESTS.md#r39) in [REQUESTS](../REQUESTS.md)):* the table above holds for the default launch only. The Chromium profiles in `web-tests/playwright.config.ts` start with `--use-angle=vulkan` and, for WebGPU, `--enable-features=Vulkan,VulkanFromANGLE --enable-unsafe-webgpu`. Four of the five profiles then draw on the graphics card, and Chromium gets a real WebGPU adapter instead of a fallback one; one profile stays on the software renderer on purpose. The sentence "Chromium tests run on the CPU" is therefore true for that one profile only.

## Sources

- WebGPU browser support: <https://web.dev/blog/webgpu-supported-major-browsers>
- wgpu on docs.rs: <https://docs.rs/crate/wgpu/31.0.1>
- egui-wgpu on docs.rs: <https://docs.rs/egui-wgpu>
- Bevy 0.20 release notes: <https://bevy.org/news/bevy-0-20/>
