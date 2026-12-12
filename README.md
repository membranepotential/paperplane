# Paperplane

A paper airplane simulator with two stages:

1. **Fold.** You get a blank sheet of paper and fold it step by step.
2. **Throw.** You throw the folded plane and a physics simulation flies it.

Both stages work, as a native program and in the browser. To start it and for what to try first, see [docs/TRY-IT.md](docs/TRY-IT.md):

```sh
cargo run --release -p paper-app     # the native program
trunk serve --release                # the browser version on http://127.0.0.1:8080
```

## Tools to build and check it

The Rust compiler comes from [rustup](https://rustup.rs), with the target `wasm32-unknown-unknown` for the browser version. Everything else the project needs (trunk for the web build, cargo-deny, node and pnpm for the browser tests, the shader linter wgsl-analyzer) is listed with its version in [mise.toml](mise.toml):

```sh
mise trust && mise install    # once, and after mise.toml changed
mise exec -- tools/check      # every check a change must pass, with these tools
```

[mise](https://mise.jdx.dev) is a tool manager, itself written in Rust. Cargo alone cannot pin these tools: it has no way to install a dependency's program, and node, pnpm and the shader linter are not crates. Without mise, install the same versions by other means; `tools/check` uses whatever is on the `PATH`.

## Documentation

All documentation is in [docs/](docs/README.md). Start with [docs/README.md](docs/README.md): it links to every page and lists all design decisions.

| Page | Content |
|---|---|
| [docs/architecture/](docs/architecture/README.md) | Tech stack, crates, data flow, conventions, tests |
| [docs/folding/](docs/folding/README.md) | How the plane is modelled: sheet, fold steps, layers, thickness, creases |
| [docs/flight/](docs/flight/README.md) | How the flight is simulated: rigid body, air forces, integrator, validation |
| [docs/rendering/](docs/rendering/README.md) | The wgpu renderer and the papercraft look |
| [docs/interface/](docs/interface/README.md) | The screens: gallery, Fold, Shape, Throw; gestures, layout, wording |
| [docs/ROADMAP.md](docs/ROADMAP.md) | Milestones and how parallel subagents build them |
| [docs/TRY-IT.md](docs/TRY-IT.md) | How to start the program, what to try first, what is known to be weak |
| [docs/REQUESTS.md](docs/REQUESTS.md) | Every request and idea of the owner, with its state |
| [docs/research/](docs/README.md#research) | Records, aerodynamics, fold mathematics, paper, technology |

The current state of the work and the open questions are in [STATUS.md](STATUS.md).

## Decisions in short

- Rust, with our own renderer on wgpu. Runs natively and in the browser.
- No physics engine. We write the flight physics ourselves.
- Folding works step by step, as in printed folding instructions. Physical paper behaviour (thickness, crease stiffness, flex) is layered on top.
- Stylized papercraft look.

## Licence

All rights reserved. The source is public to read, not to reuse: see [LICENSE](LICENSE). Third-party files keep their own licences, for example the B612 fonts under the SIL Open Font License ([crates/paper-app/assets/fonts/OFL.txt](crates/paper-app/assets/fonts/OFL.txt)).
