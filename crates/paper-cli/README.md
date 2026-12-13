# paper-cli

Throws a plane in the simulated hall without graphics and prints what happened: where the flight ended, what kind of flight it was, one tip, and how the plane balances. The tool exists to try the flight model from a terminal, to script experiments, and to get a trajectory as a CSV file and the report as a JSON file. It is a thin shell around `paper-flight`. It flies the three hand-made fixture planes of `paper-fold`, a plane that ships with the game (`--preset`), or a plane that `paper-fold` folds from a fold program (`--program`). Without flying, it writes the crease pattern of a preset or a program as a FOLD file (`--export-fold`).

The physics is explained in [docs/flight/README.md](../../docs/flight/README.md), the library in the [README of `paper-flight`](../paper-flight/README.md).

## Architecture

The tool turns the command line into one typed value, does the work in plain functions, and prints at the edge. The value, a `Request`, is either a flight or an export of a crease pattern:

| Module | Content |
| --- | --- |
| `args` | `Args`, the command line as `clap` parses it, and its translation into a `Request`. Its doc comments are the text of `--help` |
| `request` | `Request`: `Fly` or `ExportFold`. A `FlightRequest` holds the plane (`PlaneSource`: a `Fixture`, or a `FoldSource`, which is a `Preset` or a program file), the throw (`ThrowParams`), the paper (`Paper`: `Screen` with a `PaperMode` of `paper-flight`, `Stiff` or `Bending`, or `Rigid`), the flight time and the files to write. A `FoldExport` holds a `FoldSource` and a `Destination` (standard output or a file); a fixture has no crease pattern and cannot be exported. A request holds only what can be combined |
| `flight` | `crease_pattern` folds a `FoldSource` and gives `Packet::to_fold_json` of the packet. `geometry` gets the plane: a fixture, or `parse_program` (for a preset, its stored program), `fold` and `shape`. `fly` builds the `Handling` values, flies the plane in the default hall and air and builds the `FlightReport`. For a paper of the throw screen it builds the plane's bending model as the screen does (`FlexModel` with loose layers) and flies `simulate_paper`, which records the flight of `PaperFlight::new` and, for bending paper, how far it bent at a fold and between the folds (`FlexModel::bend`), looked at every 5 ms as the throw screen looks. `Unbendable` says why a plane has no bending model |
| `words` | Every line of text, from the typed values. `paper-flight` gives no words, only data (decision D20); the app has its own wording |
| `files` | The CSV file of `--csv`, and the JSON file of `--report` (`Document`), written by `serde_json` from the types of `paper-flight`. The FOLD file of `--export-fold` is written by `main`, as `paper-fold` gives it |
| `error` | `Error`: why a run failed, with the message `main` prints |
| `main` | `run` calls `fly` or `export_fold`; `fly` does the steps in order and prints each result as soon as it is known; `main` turns an error into a message and the exit code 1 |

```text
command line ─▶ Args ─▶ Request::ExportFold ─▶ crease_pattern ─▶ FOLD file or standard output (--export-fold)

command line ─▶ Args ─▶ Request::Fly ─▶ geometry ─▶ FlightModel ─▶ fly ─▶ Flight ─┬▶ words ─▶ lines of text
                                         (fixture or folded program)                ├▶ files ─▶ CSV file (--csv)
                                                                                    └▶ files ─▶ JSON file (--report)
```

The paper decides how the plane flies. The two papers of the throw screen go through `simulate_paper` of `paper-flight`, which records the flight of `PaperFlight::new`, the one function that chooses how a throw flies, for the screen too (decisions D68 and D73 in the flight docs):

| Option | `Paper` | Flies | Folds up |
| --- | --- | --- | --- |
| none | `Screen { mode: PaperMode::Stiff, .. }` | `Simulation::stiff_watched`: a stiff body, with the bending model beside it | Where a part of the bending model turns more than 45° against its fold line for 40 ms |
| `--bending` | `Screen { mode: PaperMode::Bending, .. }` | `Simulation::flexible`: the paper bends | By the same rule |
| `--stiff` | `Rigid` | `simulate`: a stiff body | Never |

So a throw of the tool lands where the same throw on the throw screen lands, and the `paper-cli` line that the session log keeps for each throw reproduces the result card. A plane whose bending cannot be worked out flies `Simulation::new` with either paper of the screen and never folds up, as on the screen; the output then says so in a line `paper:`.

The older stiffness check of D21 (`CheckedFlight`, `simulate_with_structure`), which ended a flight when a member turned more than 30°, is no longer flown here: it folded up throws that the screen flies to the end (review R13).

The tool takes angles in degrees and converts them to `paper_geom::Angle`. It does not check the numbers itself: `paper-flight` checks them, and the tool prints its error.

## Usage

```sh
cargo run --release -p paper-cli -- --plane dart --speed 15 --elevation 10
```

```text
plane:     dart, 4.99 g, centre of mass at x = -12.0 mm
throw:     15.0 m/s, heading 0.0°, elevation 10.0°, pitch 5.0°, bank 0.0°, yaw 0.0°, from 1.80 m
landing:   the floor after 1.69 s, 15.95 m from the throw line (x 15.95, y -0.00, z +0.00 m)
flight:    glided; 1.69 s in the air, 2.73 m high at most, 8.4 m/s and 34° below the horizon at the end
events:    1.69 s touched the floor
tip:       bend the trailing edge up a little
balance:   nose-heavy; centre of mass at 52.4 % of the length behind the nose, neutral point at 56.3 %
trim:      balances at 0.0° angle of attack, glides at 14.1 m/s, 89° below the horizon; stalls at 36.0°
speeds:    no range, the plane is not balanced; cannot fly level below 1.9 m/s
yaw:       a small error of the release dies down; the two sides are alike
```

- **plane:** the plane, its mass, and where its centre of mass lies along the length, in the frame of the fixture.
- **throw:** the throw as the simulation got it.
- **paper:** printed only for a plane whose bending cannot be worked out, with the reason: it flies stiff and never folds up.
- **landing:** what the plane touched first (the floor, the back wall behind the thrower, the far wall, a side wall, the roof or a beam under the roof), the time since release, and the point of first contact. `x` is the distance along the hall from the throw line, `y` the height, `z` the distance to the right of the centre line. The thrower stands at `x = 0`, `z = 0`. If the air folded the plane up instead, the line starts with `folded up:` (see below).
- **flight:** the class of the flight (`FlightClass`: glided, dived, stalled, looped, tumbled, rolled over, turned away, hit a wall or the roof, folded up), the time in the air, the greatest height of the centre of mass, and speed and direction at the end.
- **events:** what happened, with the time since release. At most eight are printed, the first seven and the last; the report file has all.
- **tip:** the one change that would help most, or `none`.
- **balance:** whether the plane is nose-heavy (its glide is steeper than 30° and it balances on the fast side of its best glide, or it has no lift), balanced, or tail-heavy (it balances nowhere, or on the slow side of its best glide with a glide steeper than 30°), and where its centre of mass and its neutral point lie, as a share of the length behind the nose. The neutral point is that of small angles of attack; a plate with sharp edges can balance with its centre of mass behind it (see `Balance` in `paper-flight`).
- **trim:** the angle of attack at which the plane balances, the steady glide at that angle, and the stall angle.
- **speeds:** the release speeds the plane takes in a level throw (its path stays within 30° of the horizon), the speed above which it goes over the top, and the slowest speed of level flight. A plane that is not balanced has no range, and neither has a balanced one whose path dips by more than 30° from every level throw.
- **yaw:** whether a small error of the release (3° of yaw and bank) dies down or grows into a roll-off, and whether the two sides of the plane are alike.

The fixture dart is flat: without an upward bend it balances at zero lift, which the report calls nose-heavy. Thrown at 15 m/s it still flies 16 m, like a real dart, and comes down on a path of 34°. The air carried most of its weight on the way, so the flight is a glide, not a dive (decision D36). The tip is still to bend the trailing edge up: the fault of the plane comes first.

A weighted plate, released gently from 3 m, glides for more than six seconds:

```sh
cargo run --release -p paper-cli -- --plane weighted-plate --folds 6 --speed 2 --pitch 10 --height 3
```

```text
plane:     weighted plate with 6 folds, 0.96 g, centre of mass at x = +8.4 mm
throw:     2.0 m/s, heading 0.0°, elevation 0.0°, pitch 10.0°, bank 0.0°, yaw 0.0°, from 3.00 m
landing:   the floor after 6.74 s, 11.10 m from the throw line (x 11.10, y 0.00, z -0.07 m)
flight:    glided; 6.74 s in the air, 3.01 m high at most, 1.7 m/s and 15° below the horizon at the end
events:    6.74 s touched the floor
tip:       none
balance:   balanced; centre of mass at 33.1 % of the length behind the nose, neutral point at 23.1 %
trim:      balances at 12.0° angle of attack, glides at 1.7 m/s, 15° below the horizon; stalls at 17.5°
speeds:    1.3 to 2.4 m/s, loops above 4.5 m/s; cannot fly level below 1.6 m/s
yaw:       a small error of the release dies down; the two sides are alike
```

The point of contact is a corner of the plane, here the tip of the left wing, 7 cm from the centre line.

Write the trajectory to a file:

```sh
cargo run --release -p paper-cli -- --plane dart --speed 15 --elevation 10 --csv flight.csv
```

```text
plane:     dart, 4.99 g, centre of mass at x = -12.0 mm
throw:     15.0 m/s, heading 0.0°, elevation 10.0°, pitch 5.0°, bank 0.0°, yaw 0.0°, from 1.80 m
landing:   the floor after 1.69 s, 15.95 m from the throw line (x 15.95, y -0.00, z +0.00 m)
flight:    glided; 1.69 s in the air, 2.73 m high at most, 8.4 m/s and 34° below the horizon at the end
events:    1.69 s touched the floor
tip:       bend the trailing edge up a little
balance:   nose-heavy; centre of mass at 52.4 % of the length behind the nose, neutral point at 56.3 %
trim:      balances at 0.0° angle of attack, glides at 14.1 m/s, 89° below the horizon; stalls at 36.0°
speeds:    no range, the plane is not balanced; cannot fly level below 1.9 m/s
yaw:       a small error of the release dies down; the two sides are alike
trajectory: 3390 samples written to flight.csv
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
cargo run --release -p paper-cli -- --program crates/paper-fold/presets/the_stable.ron --speed 6 --elevation 10
```

```text
plane:     the_stable, 4.52 g, centre of mass at x = +97.0 mm
throw:     6.0 m/s, heading 0.0°, elevation 10.0°, pitch 5.0°, bank 0.0°, yaw 0.0°, from 1.80 m
landing:   the floor after 1.63 s, 7.25 m from the throw line (x 7.25, y 0.00, z +0.00 m)
flight:    glided; 1.63 s in the air, 2.12 m high at most, 5.8 m/s and 29° below the horizon at the end
events:    1.63 s touched the floor
tip:       none
balance:   balanced; centre of mass at 43.4 % of the length behind the nose, neutral point at 51.7 %
trim:      balances at 6.4° angle of attack, glides at 5.5 m/s, 17° below the horizon; stalls at 27.5°
speeds:    4.1 to 7.8 m/s, loops above 16.5 m/s; cannot fly level below 2.3 m/s
yaw:       a small error of the release grows; the two sides are alike
```

The plane is named after the file. `--program` cannot be combined with `--plane` or `--folds`. A file that cannot be read, is not a fold program, or describes a fold that `paper-fold` refuses prints the file name with the reason and ends with the exit code 1.

A plane that is thrown harder than its paper holds folds up in the air, and the flight ends there (decision D68). The Basic, thrown at 25 m/s, folds up 0.12 s after the release:

```sh
cargo run --release -p paper-cli -- --program crates/paper-fold/presets/the_basic.ron --speed 25 --elevation 10 --report flight.json
```

```text
plane:     the_basic, 4.52 g, centre of mass at x = +132.8 mm
throw:     25.0 m/s, heading 0.0°, elevation 10.0°, pitch 5.0°, bank 0.0°, yaw 0.0°, from 1.80 m
folded up: part 2 gave way after 0.12 s under 25.4 times the weight (x 2.59, y 1.94, z -0.00 m)
flight:    folded up in the air at part 2; 0.12 s in the air, 2.16 m high at most, 19.1 m/s and 31° below the horizon at the end
events:    0.08 s strained at part 2 (23.8 times the weight); 0.12 s folded up at part 2 (25.4 times the weight)
tip:       throw slower
balance:   balanced; centre of mass at 52.5 % of the length behind the nose, neutral point at 40.1 %
trim:      balances at 13.2° angle of attack, glides at 3.0 m/s, 19° below the horizon; stalls at 36.0°
speeds:    no range, the path dips by more than 30° from every level throw; cannot fly level below 1.8 m/s
yaw:       a small error of the release dies down; the two sides are alike
report:    written to flight.json
```

`part 2` is the index of the part in `Structure::parts` of `paper-flight`. `strained` means that the part turned more than 45° against its fold line; the event is listed from that moment, and the part folds up when it stays beyond 45° for 40 ms. With `--stiff` The Basic never folds up and dives to the floor 3.04 m out; with `--bending` its bent paper folds up after 0.16 s.

The file of `--report` holds the throw, the handling values of the plane and the flight report, as `serde` writes the types of `paper-flight`:

| Key | Type in `paper-flight` | Content |
| --- | --- | --- |
| `plane` | | The name printed in the first line |
| `throw` | `ThrowParams` | The throw |
| `handling` | `Handling` | Balance (nose, tail, centre of mass, neutral point, stall angle, trim with its glide), stall speed, yaw and sideslip stiffness, the three offsets of a lopsided plane, the bank after a release 3° off (`{"Flown": degrees}` or `"NotFlown"`), pull-up, drag from lift, gravity |
| `derived` | results of the methods of `Handling` | `balance` (`NoseHeavy`, `Balanced`, `TailHeavy`), `static_margin`, `lift_in_use`, `throw_speeds`, `yaw` (`Restoring`, `Diverging`), `lopsided` |
| `report` | `FlightReport` | `class`, `events`, `numbers`, `tip` |

Lengths are in metres, speeds in m/s, times in seconds, angles in degrees. Positions along the plane are `x` in the frame of the plane, growing toward the nose. A variant without data is a string (`"Glide"`), one with data an object (`{"TurnedAway": {"direction": "Right", "turn": 97.2}}`), a value that does not exist is `null`.

## Crease pattern

`--export-fold` does not throw the plane. It folds the plane of `--preset` (a plane that ships with the game, named by its file in `crates/paper-fold/presets/`) or `--program`, and writes its crease pattern as a FOLD file, version 1.2, to a path:

```sh
cargo run --release -p paper-cli -- --preset classic_dart --export-fold dart.fold
```

```text
crease pattern: written to dart.fold
```

With the path `-` the file goes to standard output, and the tool prints nothing else, so `paper-cli --preset the_basic --export-fold - > basic.fold` writes the same file. The text is what `Packet::to_fold_json` of `paper-fold` gives, written as it is: a JSON object whose first lines are

```json
{
  "edges_assignment": [
    "B",
    "V",
```

The file has the lists `vertices_coords` (metres, `frame_unit` is `"m"`), `edges_vertices`, `edges_assignment` (`B`, `M`, `V`, `F`), `edges_foldAngle` (degrees, valley folds positive, mountain folds negative) and `faces_vertices`; Origami Simulator opens it. A fixture plane (`--plane`) has no crease pattern: `clap` refuses `--export-fold` with `--plane`, with `--folds`, and with every option of a throw (`--speed`, `--stiff`, `--csv` and the others), and without `--preset` or `--program`, and ends with the exit code 2. A path that cannot be written, or a program that `paper-fold` refuses to fold, prints the reason and ends with the exit code 1.

## Options

`paper-cli --help` prints:

```text
Throw a plane in the simulated hall and print what happened, or write the crease pattern of a folded plane as a FOLD file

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

      --preset <PRESET>
          Take this plane that ships with the game, folded from its fold program, instead of a hand-made one

          [possible values: classic_dart, nakamura_lock, the_stable, the_basic, heavy_nosed, the_champ, suzanne, front_four]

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

      --stiff
          Fly the plane as a stiff body that never folds up. Without this option and without --bending the plane flies as the throw screen's stiff paper: a stiff body that folds up where a part of its bending model turns more than 45° against its fold line for 40 ms

      --bending
          Let the paper bend in the air (the flexible plane, loose layers), as the throw screen's switch "Paper bends" does. The plane folds up where a part turns more than 45° against its fold line for 40 ms

      --stiffness <STIFFNESS>
          How stiff the paper is, in times 80 g/m² copy paper, as the throw screen's slider "Stiffness" sets it: both bending moduli and the creases scale alike
          
          [default: 1]

      --csv <CSV>
          Write the trajectory to this CSV file

      --report <REPORT>
          Write the plane's handling values and the flight report to this JSON file

      --export-fold <PATH>
          Do not throw the plane. Fold the plane of --preset or --program and write its crease pattern as a FOLD file (version 1.2) to this path, or to standard output if the path is "-". The options of a throw are not allowed with it

  -h, --help
          Print help (see a summary with '-h')

  -V, --version
          Print version
```

| Option | Unit | Default | Allowed | Notes |
| --- | --- | --- | --- | --- |
| `--plane` | | `dart` | `flat-sheet`, `weighted-plate`, `dart` | The fixture planes of `paper-fold`. All are made from A4 paper of 80 g/m² |
| `--preset` | | none | `classic_dart`, `nakamura_lock`, `the_stable`, `the_basic`, `heavy_nosed`, `the_champ`, `suzanne`, `front_four` | A plane that ships with the game, folded from its fold program, named after its file. Not with `--plane`, `--folds` or `--program` |
| `--folds` | count | 12 | 0 to 100 | Only for `weighted-plate`. Each fold adds a layer to the leading edge and moves the centre of mass forward. With 0 folds the plate tumbles, with 12 it glides, with 24 it dives |
| `--speed` | m/s | 5 | 0 to 60 | |
| `--elevation` | degrees | 0 | any finite angle | Negative values throw downward |
| `--pitch` | degrees | 5 | any finite angle | The angle of attack at release |
| `--bank` | degrees | 0 | any finite angle | Rolls the plane about its velocity |
| `--yaw` | degrees | 0 | any finite angle | With a positive value the air meets the plane from the left |
| `--height` | m | 1.8 | the whole plane inside the hall | The hall is 15 m high |
| `--max-time` | s | 60 | 0 to 600 | If the plane is still in the air, the tool prints its last position instead of a landing, and the report describes the flight so far |
| `--stiff` | | off | | Without it and without `--bending` the plane flies as the throw screen's stiff paper (D68 of the flight docs): stiff, but it folds up when a part of its bending model turns more than 45° against its fold line for 40 ms. The session journal names no option for a throw of stiff paper. Working out how the plane bends takes 0.1 to 2 s before the flight; `--stiff` needs no bending model |
| `--bending` | | off | not with `--stiff` | The paper bends in the air (D46 to D49 of the flight docs) and folds up by the same rule. Prints one more line, `bending:`, with how far the paper bent at a fold and between the folds, as the result card says it (`FlexModel::bend`). The throw screen's switch "Paper bends" flies this, and the session journal names this option for a throw of bending paper |
| `--stiffness` | times copy paper | 1 | above 0; not with `--stiff` | How stiff the paper is, in times 80 g/m² copy paper: both bending moduli and the creases scale by it (`StiffnessParams::times`), as the throw screen's slider "Stiffness" does. The session journal names this option for a throw whose paper is not copy paper. A value outside what the bending model takes flies the plane stiff, with the reason in the line `paper:` |
| `--csv` | path | none | | An existing file is overwritten |
| `--report` | path | none | | An existing file is overwritten |
| `--export-fold` | path | none | `-` for standard output; needs `--preset` or `--program`; not with the options of a throw | Writes the crease pattern as a FOLD file and does not throw. An existing file is overwritten |

The hall (120 m long, 30 m wide, 15 m high, throw line 2 m from the back wall), the air and the parameters of the force model are the defaults of `paper-flight`. The tool has no options for them.

## Tests

```sh
cargo test -p paper-cli
```

| Test | Covers |
| --- | --- |
| `args::tests::the_arguments_are_consistent` | The `clap` definition has no conflicting options |
| `args::tests::the_readme_shows_the_help_text` | The block under [Options](#options) equals what `--help` prints |
| `args::tests::without_options_the_dart_is_thrown_by_default` | The defaults: the dart, the default throw of `paper-flight`, the throw screen's stiff paper, 60 s, no files |
| `args::tests::each_number_lands_in_its_field` | `--speed`, `--heading`, `--elevation`, `--pitch`, `--bank`, `--yaw`, `--height` and `--max-time` reach their field; `--elevation -10` is a number, not an option |
| `args::tests::the_plane_comes_from_plane_folds_or_program` | `--plane`, `--folds` (only for the weighted plate, 0 to 100) and `--program`, which excludes both |
| `args::tests::stiff_and_bending_choose_the_paper` | `--stiff` and `--bending`, which exclude each other |
| `args::tests::a_preset_is_a_plane_to_throw` | `--preset` names a plane that ships with the game; an unknown name and `--program` or `--plane` with it are refused |
| `args::tests::export_fold_asks_for_the_crease_pattern_of_a_folded_plane` | `--export-fold` makes the request an export of a preset or a program, to a file or (`-`) to standard output |
| `args::tests::export_fold_refuses_fixtures_and_the_options_of_a_throw` | `--export-fold` without `--preset` or `--program`, with `--plane`, or with an option of a throw is refused |
| `flight::tests::the_default_paper_flies_as_the_screens_stiff_paper` | Without options each throw ends exactly as `Simulation::stiff_watched` with the screen's bending model ends it: the three stiff throws of review R13 (The Stable at 25 m/s hits the wall behind the line after 1.19 s, The Basic dives 3.25 m in 0.42 s at 15 m/s and folds up after 0.12 s at 25 m/s) and every gallery plane at 10 and 20 m/s |
| `flight::tests::bending_paper_flies_as_the_screens_bending_paper` | `--bending` ends as `Simulation::flexible` with the screen's bending model, and keeps how far it bent |
| `args::tests::csv_and_report_name_the_files` | `--csv` and `--report` |
| `args::tests::help_and_version_print_and_stop` | `--help` and `--version` |
| `tests::numbers_that_cannot_be_flown_give_a_message` | Bad numbers end in a message, not in a panic or an endless flight |
| `tests::a_fold_program_is_folded_and_thrown` | `--program` with a preset gives a plane that flies |
| `tests::a_program_that_cannot_be_used_gives_a_message` | A missing file, a file that is no fold program and a program that `paper-fold` refuses end in a message with the file name |
| `tests::the_report_file_holds_the_throw_the_handling_and_the_flight` | `--report` writes JSON with the throw, the handling values and the report of a preset's glide |
| `tests::the_csv_file_has_one_row_per_sample` | `--csv` writes the header and one row per physics step |
| `tests::a_file_that_cannot_be_written_gives_a_message` | A file that cannot be written ends in a message with its path |
| `tests::a_plane_that_folds_up_ends_its_flight_unless_it_is_flown_stiff` | The Basic at 25 m/s folds up and gets the tip to throw slower; with `--stiff` it does not fold up |
| `tests::bending_paper_bends_and_can_fold_up` | With `--bending` The Basic folds up at 15 m/s and the dart bends without folding up; a flight time without end is refused |
| `words::tests::every_line_has_its_label_and_no_line_is_empty` | The four lines about the plane, for the three fixtures |
| `words::tests::counts_and_sides_are_worded` | The words for classes, events, tips and members; a long list of events is shortened |
| `words::tests::a_plane_that_cannot_bend_is_said_to_fly_stiff` | The line `paper:` for a plane without a bending model |
| `the_fold_file_of_a_preset_has_the_fields_of_the_writer` (in `tests/export_fold.rs`) | The exported file of a preset is JSON with the fields of `to_fold_json`, one angle and one letter per edge, and the tool names the file |
| `a_preset_and_its_program_file_give_the_same_bytes` (in `tests/export_fold.rs`) | A preset and its `.ron` file give the same bytes, to standard output and to a file |
| `an_export_with_the_options_of_a_throw_is_refused` (in `tests/export_fold.rs`) | An export with `--speed`, `--stiff`, `--csv` or `--plane`, or without a source, ends with the exit code 2 and writes no file |
| `an_export_that_fails_says_why_and_exits_with_1` (in `tests/export_fold.rs`) | A path that cannot be written and a program that does not fold end in a message, the exit code 1 and no output |
| `the_examples_of_the_readme_print_what_it_shows` (in `tests/readme.rs`) | Every example call in this README, run with the built binary, prints the text shown after it and ends with the exit code 0, or 1 for a refused throw |

The flight, the report and the handling values are tested in `paper-flight`.
