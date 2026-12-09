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

## Sources

- WebGPU browser support: <https://web.dev/blog/webgpu-supported-major-browsers>
- wgpu on docs.rs: <https://docs.rs/crate/wgpu/31.0.1>
- egui-wgpu on docs.rs: <https://docs.rs/egui-wgpu>
- Bevy 0.20 release notes: <https://bevy.org/news/bevy-0-20/>
