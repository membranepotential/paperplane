# Research: mathematics and mechanics of folding

*Researched on 2026-12-09. Facts marked **unverified** come from one source only or from memory and must be checked before we rely on them.*

Back to the [docs index](../README.md).

Used by: [folding](../folding/README.md), mainly [D5](../folding/README.md#d5-step-by-step-folds-with-physical-behaviour-on-top) and [D8](../folding/README.md#d8-the-fold-operation-enforces-the-rules).

- **Maekawa's theorem.** At every interior vertex of a flat-folded crease pattern, the number of mountain creases and the number of valley creases differ by exactly 2.
- **Kawasaki's theorem.** At every interior vertex, the angles between consecutive creases, taken alternately, sum to 180° on each side.
- Both conditions are necessary for each vertex. They are not sufficient for the whole pattern. Deciding whether a free crease pattern folds flat is NP-complete (Bern and Hayes).
- **Simple folds.** Arkin et al., "When Can You Fold a Map?", define a simple fold as: fold some layers along one straight line by 180°. Not every origami model can be made from simple folds (the crane cannot). Paper planes mostly can.
- **Huzita–Justin axioms.** Seven ways to define one fold line from existing points and lines, for example "fold point A onto point B" or "fold line a onto line b". Folding instructions are written in these terms.
- **FOLD** is a JSON file format for crease patterns and folded states (Demaine, Ku, Lang). Origami Simulator and Rabbit Ear read it.

## Physical fold simulation

Origami Simulator (Ghassaei, Demaine, Gershenfeld) simulates folding as a mesh of springs. This type of model is called **bar-and-hinge**: the edges of a triangle mesh are stiff bars, and each pair of neighbouring triangles is joined by a torsional spring. Creases are springs with a target angle, the spring inside a flat face keeps it flat. The simulator does not handle paper thickness and does not prevent layers from passing through each other.

Measurements of real creases treat a crease as a torsional spring with two parameters: a **rest angle**, to which the crease returns when released, and a stiffness. One study measured 0.047 ± 0.011 N per radian of crease stiffness per metre of crease length on perforated paper hinges. The value depends strongly on the paper and on how hard the crease was pressed.

## Sources

- Kawasaki's theorem: <https://en.wikipedia.org/wiki/Kawasaki%27s_theorem>
- Arkin et al., When Can You Fold a Map?: <https://arxiv.org/abs/cs/0011026>
- FOLD specification: <https://edemaine.github.io/fold/doc/spec.html>
- Origami Simulator paper: <https://erikdemaine.org/papers/OrigamiSimulator_Origami7/paper.pdf>
- Crease stiffness measurement (Kresling study): <https://arxiv.org/pdf/2008.07421>
- Plasticity of folded sheets: <https://arxiv.org/pdf/2004.11825>
