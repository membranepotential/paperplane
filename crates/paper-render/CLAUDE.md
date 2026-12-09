# paper-render

The wgpu renderer. Spec: [docs/rendering/README.md](../../docs/rendering/README.md), decisions D14 and D15.

- **No winit here.** The app owns the window and hands over a surface target. This crate also draws to an offscreen image, which is how tests and agents look at the result.
- **Scene description and GPU state are separate.** What to draw (plane geometry, transform, camera, overlay lines) is plain data in `f64`. Vertex data is `f32`.
- **WebGL2 limits (D15).** No compute shaders, no storage buffers, one colour target per pass. A feature that needs more must have a fallback, and the decision record is updated.
- **Versions.** wgpu 30 belongs to egui 0.38 and winit 0.30. Do not raise one alone.
- **Shaders** are `.wgsl` files under `shaders/`. No texture files; materials are procedural.
- **The look (D14):** cozy but technical, minimal, stylized shapes with realistic light. Check changes by rendering an image and looking at it.
- **Tests.** The mesh builder and the camera math have unit tests. An image test renders a fixture headless and tolerates small GPU differences. It skips with a clear message when no GPU adapter exists.

```sh
cargo test -p paper-render
```
