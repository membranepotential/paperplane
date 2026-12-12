# paper-cli

A command-line tool without graphics: fold a preset, fly it, print the result, write a trajectory file, or write the crease pattern of a plane as a FOLD file. Tests, continuous integration and coding agents use it to check results without a window.

- **No logic of its own.** It parses arguments, calls `paper-fold` and `paper-flight`, and formats output.
- **Output is stable and easy to parse:** plain numbers with units in the labels, CSV for trajectories.
- **Errors** go to stderr with a non-zero exit code. No panics on bad arguments or bad files.

```sh
cargo run -p paper-cli -- --help
```
