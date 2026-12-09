# paper-render

The wgpu renderer. Spec: [docs/rendering/README.md](../../docs/rendering/README.md), decisions D14 and D15.

- **No winit here.** The app owns the window and hands over a surface target. This crate also draws to an offscreen image, which is how tests and agents look at the result.
- **Scene description and GPU state are separate.** What to draw (plane geometry, transform, camera, overlay lines) is plain data in `f64`. Vertex data is `f32`.
- **WebGL2 limits (D15).** No compute shaders, no storage buffers, one colour target per pass. A feature that needs more must have a fallback, and the decision record is updated.
- **Versions.** wgpu 30 belongs to egui 0.38 and winit 0.30. Do not raise one alone.
- **Shaders** are modules under `shaders/`, linked into one WGSL text per pipeline by `src/shader.rs`. No texture files; materials are procedural. The rules:
  - **Valid by the WGSL specification, not only for wgpu.** wgpu's compiler (naga) accepts code that browsers reject, for example `a * b ^ c * d`. Put parentheses around the operands of `^`, `&` and `|` when they contain another operator, and call derivative functions (`dpdx`, `fwidth`, texture sampling with implicit level) only from uniform control flow.
  - **Run `tools/lint-shaders` before reporting shader work as done.** It runs three checks and fails on any finding: wgsl-analyzer (the checker the editor uses, with its formatter), naga, and Chromium's compiler. `tools/lint-shaders --fix` formats the files. The naga check is also part of `cargo test`; the Chromium check is the browser test `web-tests/tests/shaders.spec.ts`.
  - **Imports.** A file that imports is `.wesl`, a file without imports stays `.wgsl` (wgsl-analyzer runs its naga check only on `.wgsl`). Import with `import package::<module>::{…};` at the start of a line. A new file needs an entry in `Module` in `src/shader.rs`. `common` is a reserved word and cannot be a module name.
  - **Constants come from Rust.** Never edit `shaders/constants.wgsl`: change the Rust value, then run `UPDATE_SHADER_CONSTANTS=1 cargo test -p paper-render constants_file`. A test fails when the file is stale.
  - **Document a shader change** in the shader section of `README.md` in the same commit: what the file draws and its inputs.
- **The look (D14):** cozy but technical, minimal, stylized shapes with realistic light. Check changes by rendering an image and looking at it.
- **Tests.** The mesh builder and the camera math have unit tests. An image test renders a fixture headless and tolerates small GPU differences. It skips with a clear message only when the machine has no GPU adapter at all; any other GPU error fails it. Run it on OpenGL too (`WGPU_BACKEND=gl`), which is the code path of the WebGL2 fallback.

```sh
cargo test -p paper-render
WGPU_BACKEND=gl cargo test -p paper-render
tools/lint-shaders
```
