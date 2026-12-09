# Paperplane

A paper airplane simulator with two stages:

1. **Fold.** You get a blank sheet of paper and fold it step by step.
2. **Throw.** You throw the folded plane and a physics simulation flies it.

The foundation is built: the workspace, the geometry crate and the contracts between crates. Folding, flight and rendering are next, see [docs/ROADMAP.md](docs/ROADMAP.md).

## Documentation

All documentation is in [docs/](docs/README.md). Start with [docs/README.md](docs/README.md): it links to every page and lists all design decisions.

| Page | Content |
|---|---|
| [docs/architecture/](docs/architecture/README.md) | Tech stack, crates, data flow, conventions, tests |
| [docs/folding/](docs/folding/README.md) | How the plane is modelled: sheet, fold steps, layers, thickness, creases |
| [docs/flight/](docs/flight/README.md) | How the flight is simulated: rigid body, air forces, integrator, validation |
| [docs/rendering/](docs/rendering/README.md) | The wgpu renderer and the papercraft look |
| [docs/ROADMAP.md](docs/ROADMAP.md) | Milestones and how parallel subagents build them |
| [docs/research/](docs/README.md#research) | Records, aerodynamics, fold mathematics, paper, technology |

The current state of the work and the open questions are in [STATUS.md](STATUS.md).

## Decisions in short

- Rust, with our own renderer on wgpu. Runs natively and in the browser.
- No physics engine. We write the flight physics ourselves.
- Folding works step by step, as in printed folding instructions. Physical paper behaviour (thickness, crease stiffness, flex) is layered on top.
- Stylized papercraft look.
