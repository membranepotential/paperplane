# The session log: where it is and how to read it

For the owner, who sends or points to a session log, and for the later reader, who finds in it the moment a comment talks about. The design is in [logging.md](logging.md) (D63 to D65); the code is in `crates/paper-app/src/journal/`.

Back to the [architecture page](README.md) or the [docs index](../README.md).

## What is kept, and where

Paperplane keeps a log of every session on the machine that runs it. Nothing is sent anywhere. The menu entry "Session log" says where the log of this session is and offers it; the About panel says it in one line.

| Where Paperplane runs | Where the log is | How to get it |
|---|---|---|
| Natively (Linux) | `$XDG_STATE_HOME/paperplane/sessions/`, else `~/.local/state/paperplane/sessions/`; one folder per session, named by its local start, such as `2026-12-10T15-03-22` | Menu, "Session log", "Show the folder" opens the folder in the file manager. The file `latest` in `sessions/` names the newest session's folder. |
| Natively (Windows, macOS) | `%LOCALAPPDATA%\Paperplane\sessions`; `~/Library/Logs/Paperplane/sessions` | As on Linux. |
| In a browser | In the tab: the last events (1 MiB) in `sessionStorage`, which survives a reload but not the closed tab | Menu, "Session log", "Download the session log" downloads one file, `paperplane-session-<start>.jsonl`. |
| On a phone (the browser build) | As in a browser | The same button. Android: the file is in the Downloads folder (the Files app); send it from there by mail or a messenger. iPhone: Safari asks whether to download; the file is then in the Files app under Downloads, and the share button sends it. Download before you close the tab. |

The first native session that keeps a log says so once in the notice strip, with "More", which opens the panel. The browser says it only in the menu and in the About panel, because its log stays in the tab.

**Switch it off.** Natively: start with `--journal off`, or set `PAPERPLANE_JOURNAL=off`. `--journal events` keeps the events and the kept planes but not the input record. In the browser the event log is always kept in the tab; `?journal=full` in the address adds the input record. Old native sessions go by themselves: the newest 30 stay, at most 512 MiB together.

## The files of a session

| File | What it holds |
|---|---|
| `events.jsonl` | The event log: one JSON object per line, with `t` (seconds since the start, the program's own clock), `frame`, `clock` (time of day) and `kind`. What the player did (`screen`, `pressed`, `key`, `typed`, `fold_made`, `line_offered`, `move_chosen`, `fold_refused`, `shape_settled`, `thrown`, `landed`, `shelf`, `answered` and more) and what the program answered (`notice`, `gpu`, `log`, `panic`, `slow_frame`). The list is in [logging.md](logging.md#d63-one-journal-per-session-in-three-layers). |
| `input.jsonl` | The input record (mode `full`, the native default): every call into the core, so that a replay without a window reaches the same state. |
| `planes/NNNN-rest.ron` | The fold program when it came to rest after a change. Opens with `paperplane --program <file>` or "Open a file". |
| `planes/NNNN-throw-K.ron` | The fold program of throw K. Its header names the `paper-cli` call that throws it again; that call lands where the result card said (`tests/journal_throw.rs`). |
| `planes/NNNN-refused.ron` | A line the fold screen refused: the steps before it and the refused step (with its mirror partner, if that one was refused). `paper_fold::fold` refuses it again with the same error (`fold_stage/tests/journaled.rs`), so a reader can hand it to the engine. |
| `latest` (in `sessions/`) | The name of the newest session's folder. |

A downloaded browser log is one file with the three parts in sections: the events, the input record and the kept planes. The commands below read it as they read a folder.

## The three commands

`<session>` is a session's folder, a downloaded file, or `latest`, the newest session in `$XDG_STATE_HOME/paperplane/sessions`.

**`paperplane --journal-summary <session>`** prints the timeline: one line per event that matters, with the time of day, the seconds since the start and the frame number, and totals at the end. An excerpt of a session the random player played:

```text
Session of 2026-12-10T16:24:15+01:00: Paperplane 0.1.0 on linux x86_64, journal full.

Timeline: time of day, seconds since the start, frame.
16:24:15       0.0 s  #0       opened the gallery's classic_dart
16:24:16       1.7 s  #101     screen: Fold
16:24:16      10.3 s  #619     line after step 0: Fold grey (Its mirror image does not fold.), Tuck grey (Its mirror image does not fold.), InsideReverse grey (Needs a flap folded in two, the line across its fold.), OutsideReverse grey (Needs a flap folded in two, the line across its fold.)
16:24:16      10.3 s  #619     Fold line after step 0 refused: "This fold moves paper that its mirror image is built on. Switch Mirror off to fold one side only."; planes/0002-refused.ron
16:24:16      17.1 s  #832     screen: Throw
16:24:16      17.2 s  #838     throw 1: 3.00 m/s, 10.1° up, 0.1° across, nose 5.0°, bank -0.5° (AimAndHold); planes/0003-throw-1.ron
16:24:16      18.6 s  #924     throw 1 ended: 2.75 m in 0.91 s; "Dived into the floor."
16:24:18      43.5 s  #2398    series of throws at 3.00 m/s
16:24:18      54.3 s  #2401    throw 2: 2.97 m/s, 18.5° up, 21.6° across, nose 5.7°, bank -2.0° (Series); planes/0006-throw-2.ron
16:24:18      54.3 s  #2401    throw 2 ended: 2.24 m in 0.95 s; "Dived into the floor."
...
16:24:19      54.4 s  #2409    series ended after 20 throws

Totals: 0 fold steps made, 0 changed, 0 removed, 1 refused; 21 throws, 21 landed; 0 notices; 0 GPU events; 0 panics; 0 warnings or errors; 0 slow frames (longest 0 ms).
```

(The random player runs faster than a person, so its clock times bunch up; in a real session they spread out.)

**`paperplane --journal-pictures <session> --out <folder> --at <moment> [--at <moment> ...]`** replays the input record into a fresh core with the GPU and writes a picture of the window at each moment. A moment is `throws` (the end of every throw), a frame number such as `924`, or a time of day `HH:MM` or `HH:MM:SS` (the frame at that time: from the last event before it, counted on in the program's own clock). It needs the input record (mode `full`) and a GPU. It prints the files it wrote:

```text
$ paperplane --journal-pictures latest --out pictures --at 924 --at 16:24:18
pictures/frame-000924.png
pictures/at-16-24-18.png
```

**`paper-cli --program <planes/NNNN-throw-K.ron> <options>`** throws a kept plane again without the interface. The options are in the file's header and in the `thrown` event (`settings`).

For anything else, `jq` reads the event log: `jq -c 'select(.kind == "fold_refused")' events.jsonl` lists the refused lines with their error and kept file.

## How to find the moment a comment talks about

1. Find the session. If the comment came with a downloaded file, that file is the session. Natively, take the folder whose name is the day and start time of the comment's session; `latest` is the newest.
2. Run `paperplane --journal-summary <session>` and find the moment: by the time of day ("about 14:30" is the column on the left), by the throw ("the third throw" is the line `throw 3`), or by what the player did ("the reverse fold was refused" is a line `... refused`).
3. Note the frame number of that line (the `#` column).
4. If the comment is about a picture ("it looked wrong"), run `paperplane --journal-pictures <session> --out <folder> --at <frame>`, and a few frames before it, and look at the pictures.
5. If the comment is about a fold, open the kept file the line names (`planes/NNNN-refused.ron` or `-rest.ron`) with `paperplane --program <file>`, or hand it to `paper_fold::fold` in a test. The `fold_refused` event holds the engine's error and the step; `line_offered` holds the moves the list "What the line does" showed and why each grey one was grey.
6. If the comment is about a flight, throw the kept file again with `paper-cli` and the options of its `thrown` event; the landing is in the `landed` event.
7. If the summary shows nothing at that moment, read the events around the frame with `jq 'select(.frame >= F - 120 and .frame <= F + 60)' events.jsonl`: presses, keys and typed text are there.
