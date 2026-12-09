# paper-app

The program `paperplane`: window, input, the fold stage and the throw stage, panels, and the web entry point. Spec: [docs/architecture/README.md](../../docs/architecture/README.md), sections "Application state" and "Web".

- **Thin shell (D4).** No fold rules and no physics here. This crate turns input into a `FoldProgram` and `ThrowParams`, calls the core crates, and hands the result to the renderer.
- **The throw stage cannot be entered with a broken plane.** It takes a value that can only be built from a program that folds and shapes without error.
- **Input works by mouse and by touch.** No action needs a keyboard or a right click. Panels fit a phone screen.
- **Native first.** The only target-specific code in the workspace lives here: starting the event loop and reading or writing files.
- **GPU.** Request the high-performance adapter. In the browser, use WebGL2 if WebGPU only offers a software adapter.
- **Checking.** `cargo run -p paper-app -- --screenshot <file.png>` renders one frame without a window.

```sh
cargo run -p paper-app
cargo build -p paper-app --target wasm32-unknown-unknown
```
