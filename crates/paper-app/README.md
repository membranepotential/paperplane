# paper-app

The `paperplane` program: window, input and panels on top of `paper-render`.

## Native

```sh
cargo run -p paper-app                                  # open the window
cargo run -p paper-app -- --screenshot /tmp/plane.png   # render the start view to a PNG, no window
```

Drag with the mouse or one finger to orbit. Zoom with the wheel or by pinching with two fingers. Nothing needs a keyboard or a right click.

The environment variable `WGPU_BACKEND` picks the GPU backend, for example `WGPU_BACKEND=gl` to try the OpenGL code that the WebGL2 fallback also uses.

## Web

The crate is also a library that `wasm-pack` builds for the browser. `index.html` loads the result from `pkg/`. The page uses WebGPU where the browser offers it on a real GPU, and WebGL2 otherwise.

### Build and serve

1. Build the web package:

   ```sh
   wasm-pack build crates/paper-app --target web --no-typescript
   ```

   This writes `crates/paper-app/pkg/`. On its first run, wasm-pack downloads the `wasm-bindgen` command-line tool in the exact version that `Cargo.lock` names (currently 0.2.130). Without network access, install that version yourself and pass `--mode no-install`.

2. Serve the folder `crates/paper-app` with any static web server, for example:

   ```sh
   python -m http.server 8000 --directory crates/paper-app
   ```

3. Open <http://localhost:8000/> in the browser.

WebGPU only works in a secure context: on `localhost` or over HTTPS. Opened from another machine over plain HTTP, for example a phone on the local network, the page uses WebGL2.

### Without wasm-pack

The same works with `cargo` and `wasm-bindgen` alone:

```sh
cargo build -p paper-app --lib --target wasm32-unknown-unknown --release
wasm-bindgen --target web --no-typescript --out-dir crates/paper-app/pkg \
  target/wasm32-unknown-unknown/release/paper_app.wasm
```

The `wasm-bindgen` version must equal the `wasm-bindgen` crate version in `Cargo.lock`.

### Browser notes

- Chromium on Linux may offer WebGPU only on SwiftShader, a CPU fallback. The program detects that and uses WebGL2 on the real GPU instead.
- The program asks for the high-performance GPU. On laptops with two GPUs, Firefox otherwise uses the integrated one.
- The panel shows which adapter and backend are in use.
