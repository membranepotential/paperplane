# Research: world records and record planes

*Researched on 2026-12-09. Facts marked **unverified** come from one source only or from memory and must be checked before we rely on them.*

Back to the [docs index](../README.md).

Used by: [folding: preset planes](../folding/README.md#preset-planes), [flight, D13](../flight/README.md#d13-validation-before-tuning).

Guinness rules for the distance record, as reported by Fold'N Fly: paper no larger than A4, no heavier than 100 g/m², no glue, no cuts, no tears. One piece of clear tape of 25 × 30 mm is allowed.

## Distance

| Year | Distance | Who | Notes |
|---|---|---|---|
| 2025 | 98.43 m | Liu Liwen and team, Shanghai | Current record. Design called "Research". Fold sequence not found yet. |
| 2022 | 88.318 m | Dillon Ruble, Garrett Jensen, Nathan Erickson | A4, 100 g/m². A dart: thrown fast, almost no gliding. |
| 2022 | 77.134 m | Kim Kyu Tae, Shin Moo Joon, Chee Yie Jian | |
| 2012 | 69.14 m | Joe Ayoob (thrower), John Collins (designer) | "Suzanne", the first glider to hold the distance record. |

## Time aloft

| Year | Time | Who | Notes |
|---|---|---|---|
| 2026 | 31.2 s | Liu Liwen and team, Kunshan | Current record. Launched almost straight up. |
| 2010 | 29.2 s | Takuo Toda | "Sky King". One sheet, no cuts, no glue. |
| 1998 | 27.6 s | Ken Blackburn | |

## What the records tell us

There are two strategies, and the simulator should reward both:

- **Dart.** Small wings, low drag, thrown as fast as possible at an upward angle. The flight is mostly ballistic.
- **Glider.** Larger wings. Thrown level or steeply upward, then glides. Suzanne climbs after a level throw and glides for the last third of about 9 seconds of flight.

## Suzanne in detail

Source: John Collins' instructions in Make magazine. We could read the text but not the diagrams.

- Eleven fold steps. Two of them fold and unfold again and only leave a crease as a guide. All folds are straight folds of a flap. All are valley folds except one mountain fold (the fold in half).
- No reverse folds, squash folds or tucks are mentioned in the text.
- Tape is part of the design. Collins cuts the allowed tape into thin strips and uses them to hold layers together.
- The wings are set to a dihedral angle that changes along the plane: 165° between the wings at the nose, 155° at mid-wing.
- The throw is level, not at 45°.

Consequence for us: a model with straight folds, guide creases, tape and adjustable wing angles can represent Suzanne. The exact fold positions need the diagrams or the book.

## Sources

- Guinness World Records, farthest flight by a paper aircraft: <https://www.guinnessworldrecords.com/world-records/farthest-flight-by-a-paper-aircraft>
- Guinness World Records, longest time flying a paper aircraft: <https://www.guinnessworldrecords.com/world-records/longest-time-flying-a-paper-aircraft.html>
- Fold'N Fly, world record paper airplanes: <https://foldnfly.com/lounge/world-record-paper-airplanes.php>
- Flying Magazine on the 2022 record: <https://www.flyingmag.com/boeing-engineers-set-new-distance-record-with-paper-airplane/>
- John Collins, Suzanne instructions, Make: <https://makezine.com/projects/worlds-best-paper-airplane/>
