# paper-cli

Throws a plane in the simulated hall without graphics and prints where it lands. The tool exists to try the flight model from a terminal, to script experiments and to get a trajectory as a CSV file. It is a thin shell around `paper-flight`. It flies the three hand-made fixture planes of `paper-fold`, or a plane that `paper-fold` folds from a fold program (`--program`).

The physics is explained in [docs/flight/README.md](../../docs/flight/README.md), the library in the [README of `paper-flight`](../paper-flight/README.md).

## Architecture

The crate is one file, `src/main.rs`:

| Part | Content |
| --- | --- |
| `Args`, `Plane` | The command line, parsed by `clap` |
| `main` | Turns an error into a message and the exit code 1 |
| `geometry` | Picks the fixture plane, or reads a fold program and calls `parse_program`, `fold` and `shape` |
| `run` | Builds the `FlightModel`, calls `paper_flight::simulate` with the default hall, air and force parameters, and prints the result |
| `summary` | The line about the landing |
| `write_csv` | The trajectory as a CSV file |

```text
command line ─▶ Args ─▶ fixture or folded plane ─▶ FlightModel ─▶ simulate ─▶ Trajectory ─▶ three lines of text
                                                                             └──▶ CSV file (--csv)
```

The tool takes angles in degrees and converts them to `paper_geom::Angle`. It does not check the numbers itself: `paper-flight` checks them, and the tool prints its error.

## Usage

```sh
cargo run --release -p paper-cli -- --plane dart --speed 15 --elevation 10
```

```text
plane:     dart, 4.99 g, centre of mass at x = -12.0 mm
throw:     15.0 m/s, heading 0.0°, elevation 10.0°, pitch 5.0°, bank 0.0°, yaw 0.0°, from 1.80 m
landing:   the floor after 1.56 s, 15.11 m from the throw line (x 15.11, y 0.00, z +0.00 m)
```

- **plane:** the plane, its mass, and where its centre of mass lies along the length, in the frame of the fixture.
- **throw:** the throw as the simulation got it.
- **landing:** what the plane touched first (the floor, a wall or the ceiling), the time since release, and the point of first contact. `x` is the distance along the hall from the throw line, `y` the height, `z` the distance to the right of the centre line. The thrower stands at `x = 0`, `z = 0`.

A weighted plate, released gently from 3 m, glides for more than six seconds:

```sh
cargo run --release -p paper-cli -- --plane weighted-plate --folds 6 --speed 2 --pitch 10 --height 3
```

```text
plane:     weighted plate with 6 folds, 0.96 g, centre of mass at x = +8.4 mm
throw:     2.0 m/s, heading 0.0°, elevation 0.0°, pitch 10.0°, bank 0.0°, yaw 0.0°, from 3.00 m
landing:   the floor after 6.33 s, 12.41 m from the throw line (x 12.41, y 0.00, z -0.08 m)
```

The point of contact is a corner of the plane, here the tip of the left wing, 7.5 cm from the centre line.

Write the trajectory to a file:

```sh
cargo run --release -p paper-cli -- --plane dart --speed 15 --elevation 10 --csv flight.csv
```

```text
plane:     dart, 4.99 g, centre of mass at x = -12.0 mm
throw:     15.0 m/s, heading 0.0°, elevation 10.0°, pitch 5.0°, bank 0.0°, yaw 0.0°, from 1.80 m
landing:   the floor after 1.56 s, 15.11 m from the throw line (x 15.11, y 0.00, z +0.00 m)
trajectory: 3118 samples written to flight.csv
```

The file has one row per physics step of 0.5 ms, starting at release:

| Columns | Content | Unit |
| --- | --- | --- |
| `t` | Time since release | s |
| `x`, `y`, `z` | Position of the centre of mass, world frame (`x` down the hall, `y` up, `z` to the right) | m |
| `vx`, `vy`, `vz` | Velocity, world frame | m/s |
| `qw`, `qx`, `qy`, `qz` | Orientation as a unit quaternion that rotates the body frame into the world frame | none |
| `wx`, `wy`, `wz` | Angular velocity, body frame (`x` nose, `y` up, `z` right wing) | rad/s |

A throw that cannot be flown prints the reason and ends with the exit code 1:

```sh
cargo run --release -p paper-cli -- --speed 80
```

```text
plane:     dart, 4.99 g, centre of mass at x = -12.0 mm
throw:     80.0 m/s, heading 0.0°, elevation 0.0°, pitch 5.0°, bank 0.0°, yaw 0.0°, from 1.80 m
error: the speed is 80; it must be 0 to 60 m/s
```

An option that `clap` cannot parse, such as `--folds 200`, ends with the exit code 2.

Fold a plane from a fold program and throw it. The presets lie in `crates/paper-fold/presets/`:

```sh
cargo run --release -p paper-cli -- --program crates/paper-fold/presets/the_stable.ron --speed 10 --elevation 10
```

```text
plane:     the_stable, 4.52 g, centre of mass at x = +100.3 mm
throw:     10.0 m/s, heading 0.0°, elevation 10.0°, pitch 5.0°, bank 0.0°, yaw 0.0°, from 1.80 m
landing:   the floor after 2.30 s, 13.46 m from the throw line (x 13.46, y 0.00, z -0.00 m)
```

The plane is named after the file. `--program` cannot be combined with `--plane` or `--folds`. A file that cannot be read, is not a fold program, or describes a fold that `paper-fold` refuses prints the file name with the reason and ends with the exit code 1.

## Options

`paper-cli --help` prints:

```text
Throw a plane in the simulated hall and print where it lands

Usage: paper-cli [OPTIONS]

Options:
      --plane <PLANE>
          The hand-made plane to throw

          Possible values:
          - flat-sheet:     An unfolded A4 sheet
          - weighted-plate: A 5 cm × 15 cm plate with its leading edge folded over `--folds` times
          - dart:           The classic dart from an A4 sheet

          [default: dart]

      --program <PROGRAM>
          Fold the plane from this fold program (a RON file) instead of taking a hand-made one

      --folds <FOLDS>
          How often the leading edge of the weighted plate is folded over, 0 to 100

          [default: 12]

      --speed <SPEED>
          Speed at release, m/s

          [default: 5]

      --heading <HEADING>
          Horizontal direction of the throw, degrees: 0 along the hall, positive to the right

          [default: 0]

      --elevation <ELEVATION>
          Angle of the velocity above the horizon, degrees

          [default: 0]

      --pitch <PITCH>
          Angle of the nose above the velocity at release, degrees

          [default: 5]

      --bank <BANK>
          Roll to the right at release, degrees

          [default: 0]

      --yaw <YAW>
          Angle of the nose to the right of the velocity at release, degrees

          [default: 0]

      --height <HEIGHT>
          Height of the centre of mass at release, metres

          [default: 1.8]

      --max-time <MAX_TIME>
          Stop the flight after this many seconds, at most 600

          [default: 60]

      --csv <CSV>
          Write the trajectory to this CSV file

  -h, --help
          Print help (see a summary with '-h')

  -V, --version
          Print version
```

| Option | Unit | Default | Allowed | Notes |
| --- | --- | --- | --- | --- |
| `--plane` | | `dart` | `flat-sheet`, `weighted-plate`, `dart` | The fixture planes of `paper-fold`. All are made from A4 paper of 80 g/m² |
| `--folds` | count | 12 | 0 to 100 | Only for `weighted-plate`. Each fold adds a layer to the leading edge and moves the centre of mass forward. With 0 folds the plate tumbles, with 12 it glides, with 24 it dives |
| `--speed` | m/s | 5 | 0 to 60 | |
| `--elevation` | degrees | 0 | any finite angle | Negative values throw downward |
| `--pitch` | degrees | 5 | any finite angle | The angle of attack at release |
| `--bank` | degrees | 0 | any finite angle | Rolls the plane about its velocity |
| `--yaw` | degrees | 0 | any finite angle | With a positive value the air meets the plane from the left |
| `--height` | m | 1.8 | the whole plane inside the hall | The hall is 15 m high |
| `--max-time` | s | 60 | 0 to 600 | If the plane is still in the air, the tool prints its last position instead of a landing |
| `--csv` | path | none | | An existing file is overwritten |

The hall (120 m long, 30 m wide, 15 m high, throw line 2 m from the back wall), the air and the parameters of the force model are the defaults of `paper-flight`. The tool has no options for them.

## Tests

```sh
cargo test -p paper-cli
```

| Test | Covers |
| --- | --- |
| `the_arguments_are_consistent` | The `clap` definition has no conflicting options |
| `numbers_that_cannot_be_flown_give_a_message` | Bad numbers end in a message, not in a panic or an endless flight |
| `a_fold_program_is_folded_and_thrown` | `--program` with a preset gives a plane that flies |
| `a_program_that_cannot_be_used_gives_a_message` | A missing file and a file that is no fold program end in a message; `--program` excludes `--plane` and `--folds` |
| `negative_angles_parse` | `--elevation -10` is a number, not an option |
| `the_readme_shows_the_help_text` | The block under [Options](#options) equals what `--help` prints |

The flight itself is tested in `paper-flight`.
