# The session log: where it is and how to read it

For the owner, who sends or points to a session log, and for the later reader, who finds in it the moment a comment talks about. The design is in [logging.md](logging.md) ([D63](logging.md#d63-one-journal-per-session-in-three-layers) to [D65](logging.md#d65-the-journal-stays-on-the-machine-and-cleans-up-after-itself)); the code is in `crates/paper-app/src/journal/`.

Back to the [architecture page](README.md) or the [docs index](../README.md).

## What is kept, and where

Paperplane keeps a log of every session on the machine that runs it. Nothing is sent anywhere. The menu entry "Session log" says where the log of this session is and offers it; the About panel says it in one line. The entry reads "Session log (off)" when no log is kept (switched off, or it could not start; its panel says why), and "Session log (incomplete)" once a file of the session could not be written; the notice strip says that too, with the reason.

| Where Paperplane runs | Where the log is | How to get it |
|---|---|---|
| Natively (Linux) | `$XDG_STATE_HOME/paperplane/sessions/`, else `~/.local/state/paperplane/sessions/`; one folder per session, named by its local start, such as `2026-12-10T15-03-22`, with `-2` for a second one in the same second | Menu, "Session log", "Show the folder" opens the folder in the file manager. The file `latest` in `sessions/` names the folder of the session that started last; two programs started in the same second may each write it last. |
| Natively (Windows, macOS) | `%LOCALAPPDATA%\Paperplane\sessions`; `~/Library/Logs/Paperplane/sessions` | As on Linux. |
| In a browser | In the tab: the last events (1 MiB, in pieces of 16 KiB) in `sessionStorage`, which survives a reload but not the closed tab. A reload starts a new page load in the same log. | Menu, "Session log", "Download the session log" downloads one file, `paperplane-session-<time of the download>.jsonl`. |
| On a phone (the browser build) | As in a browser | The same button. Android: the file is in the Downloads folder (the Files app); send it from there by mail or a messenger. iPhone: Safari asks whether to download; the file is then in the Files app under Downloads, and the share button sends it. Download before you close the tab. |

The first native session that keeps a log says so once in the notice strip, with "More", which opens the panel. The browser says it only in the menu and in the About panel, because its log stays in the tab.

**Switch it off.** Natively: start with `--journal off`, or set `PAPERPLANE_JOURNAL=off` (an empty value counts as unset). `--journal events` keeps the events and the kept planes but not the input record. In the browser the event log is always kept in the tab; `?journal=full` in the address adds the input record. Old native sessions go by themselves: the newest 30 stay, at most 512 MiB together.

## The files of a session

| File | What it holds |
|---|---|
| `events.jsonl` | The event log: one JSON object per line, with `t` (seconds since the start, the program's own clock), `frame`, `clock` (time of day) and `kind`. It begins with `session` (the build's commit, the log's `format`) and, when the program closed in order, ends with `ended`. What the player did (`screen`, `pressed`, `key`, `typed`, `fold_made` with the `row` of the step list, `line_offered`, `move_chosen`, `fold_refused`, `shape_settled`, `thrown`, `landed`, `shelf`, `answered` and more) and what the program answered (`notice`, `gpu`, `log`, `panic`, `slow_frame`, `trouble`, and since format 6 `too_small` and `large_enough` when the message of a screen too small shows and goes). Since format 5, `pressed` names the control a press began on, and `<name>-beside` for a click beside a dialog or the menu called `<name>`, which closes it; format 4 named no control there. The list is in [logging.md](logging.md#d63-one-journal-per-session-in-three-layers). |
| `input.jsonl` | The input record (mode `full`, the native default): every call into the core, so that a replay without a window reaches the same state. Its paths, like those in every file of a session, start with `~` for the home folder, so that no file holds the user's name ([D78](logging.md#d78-no-file-of-a-session-holds-the-home-folder)). |
| `planes/NNNN-rest.ron` | The fold program when it came to rest after a change. Opens with `paperplane --program <file>` or "Open a file". |
| `planes/NNNN-throw-K.ron` | The fold program of throw K. Its header names the `paper-cli` call that throws it again, to run in the Paperplane repository with `SESSION` replaced by the session's folder; that call lands where the result card said (`tests/journal_throw.rs`). |
| `planes/NNNN-refused.ron` | A line the fold screen refused: the steps before it and the refused step (with its mirror image, if that one was refused). Its header says which part was refused and how to meet the refusal again. A refused fold or mirror image: `paper-cli --program <file>` and `paper_fold::fold` refuse it again with the same error (`fold_stage/tests/journaled.rs`). A fold whose mirror image has no flaps ("No flaps on the other side match this fold"): the file folds without a refusal, because the refusal is the mirror's; the header names the `paper_fold::fold_pair` call that meets it (`journal/kept.rs`, test with the review's file). |
| `latest` (in `sessions/`) | The name of the newest session's folder. |

The names of the controls in `pressed` are the test names of [the README of `paper-app`](../../crates/paper-app/README.md#reference). Added on 2026-12-11 with the free tool rows of the fold screen ([D88](../interface/README.md#d88-the-fold-tools-are-free-buttons-at-the-top-of-the-view)): `pattern-open` (the small crease pattern, which opens it large) and `pattern-close`. Their meaning changed: `fold-move` ("Tuck, reverse") is in the top row whether a line waits or not, `fold-flaps` is in the line's row on every screen, and `tool-menu` and `kind-menu` show wherever the tools do not fit in one line of the view. A session recorded before then pressed the tools, "Fold", "Cancel", "Other side" and "Mirror" in the bottom bar; replayed now, those presses hit the hint line, so its pictures part from the session at the first of them (a replay says so and stops).

Changed on 2026-12-11 with the plane page and saving ([D86](../interface/README.md#d86-a-planes-page-has-one-main-action-and-its-step-tabs-open-the-plane-shown), [D87](../interface/saving.md#d87-saving-asks-for-a-name-and-quitting-says-what-is-kept)):

- On a saved plane's page, `gallery-fold` opens the bare sheet; before, it meant "Go on folding" with every fold made.
- The first `menu-save` of a plane and every `menu-save-copy` open the name dialog `save-plane` or `copy-plane`. The `shelf` event follows the dialog's `answered`, not the press.
- `replace-plane-confirm` is "Open"; `replace-plane-save` ("Save mine first") answers `other`, a value of `answered` that is new.
- New natively: `menu-quit` and `gallery-quit` ("Quit Paperplane"), the dialogs `quit` and `quit-unkept` with their `-confirm` and `-cancel`, and `quit` in the `opening` of the input record (the program may quit itself).
- A plane file dropped or picked while a dialog, the menu or a panel is open does not open: the log has its `shelf` event and the `notice` that says so.
- New natively in the input record: `close_window`, the window's close button, before `keep_now`. A build older than this one marks that line as damaged and skips it; a replay of an older session never meets it.

`FORMAT` stays 5: these are new values and new optional fields with defaults, which a reader of format 5 reads, and no event changed its meaning in a way the reader relies on. A replay of an older session differs at the first press on a changed control, as above.

Changed on 2026-12-12 with the fold tools ([D112](../interface/README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments), [D113](../interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which)); `FORMAT` is 7:

- `line_offered` answers five moves: `squash` is new, after the tuck and the two reverse folds. `move_chosen` can name `squash`, and a squash adds two `fold_made` events in one row.
- The key 4 chooses "Align", and 5 "Free"; in format 6 the key 4 chose "Free" and 5 did nothing.
- `tool-free` stands behind `tool-advanced`, which opens the list `advanced-choice-0` ("Align") and `advanced-choice-1` ("Free"). On a narrow screen the tool list has five entries, `tool-choice-3` "Align" and `tool-choice-4` "Free" last. New controls: `step-choose-again` ("Choose the line again") in the step list, and `move-choice-4` ("Squash"). `fold-move` reads "Other folds".

A replay of a format 6 session plays its key 4 as this build's 5 and drops its key 5, so that "Free" is chosen as it was; its `line_offered` events are compared without the `squash` answer (`journal/replay.rs`, test `a_session_of_format_6_replays_its_key_4_as_free`). A press on the old "Free" button of the top row now hits "Advanced": the replay leaves the session there, and the check says so at that frame.

Changed on 2026-12-12 with the system's file dialog ([D127](../interface/saving.md#d127-natively-a-plane-file-goes-through-the-systems-file-dialog)); `FORMAT` is 8:

- Natively "Save to a file" and "Open a file" open the system's dialogs. In the input record, `give` answers `asked` and `offer` answers `picker` when a dialog opened; what the dialog answered follows later as the op `answered`, a list of `picked` (a file to open, with its text), `written` (the file and its folder), `not_written` (the folder and the error) or `cancelled` (`save` or `open`). The browser's picks are written as `answered` too; the op `picked` of older logs is still read.
- Where no dialog can be shown, `give` answers `written_without_dialog` and `offer` answers `listed_without_dialog`; the player reads that no dialog opened. `written` and `listed` keep their meaning: the folder of plane files as the usual way, as every native save and list of format 7 and before.
- The event log writes `answered` of `save-file-dialog` (`confirm` once a file was chosen, `cancel`) and of `open-file-dialog` (`cancel`); a file the open dialog chose is `shelf` with `open_file`.

A session of format 7 replays as it was played: its `written` and `listed` answers show the sentences they showed then, and the notice after a save fades as it did (`tests/journal_replay.rs`, test `a_session_of_format_7_with_a_save_to_a_file_replays_to_its_end`). A build of format 7 cannot read a log of format 8 that has a dialog's answers in it: it marks those lines as damaged.

Changed on 2026-12-13 with the throw arrow ([D117](../interface/README.md#d117-a-press-on-the-plane-throws-and-a-press-beside-it-turns-the-view), [D118](../interface/README.md#d118-an-arrow-at-the-plane-sets-the-throw), [D119](../interface/README.md#d119-shift-and-a-drag-sideways-scrub-the-flight)); `FORMAT` is 9:

- New event `arrow_set`: the end of a drag of the throw arrow, with the part dragged (`head` or `shaft`) and the throw the arrow then shows, `speed` in metres per second, `elevation` and `heading` in degrees. A drag that changes nothing writes none. The summary says "throw arrow set by its head: 7.2 m/s, 10° up, 0° across".
- New controls: `throw-plane`, `throw-arrow-head` and `throw-arrow-shaft`, and `throw-scrub-hint`, the line under the timeline.
- A press with the main button or one finger on the throw screen's hall means something else. In format 8, by aim and hold, it aimed at its place in the view and charged a throw; now it throws only on the plane, takes the arrow on its head or shaft, and turns the view anywhere else. Shift with a drag sideways moves the replay's moment instead of turning the view.

A replay of a session of format 8 or older that throws by aim and hold with a press on the hall leaves the session at that press: the press now turns the view, no `thrown` event follows, and the check says so at that frame. Sessions that throw with the exact values and "Throw", or that do not throw, replay to their end, as the stored format 7 session does (`tests/journal_replay.rs`). A build of format 8 reads a log of format 9 but does not know `arrow_set`: it marks those lines as damaged.

A downloaded browser log is one file with the three parts in sections: the events, the input record and the kept planes. The commands below read it as they read a folder. After a reload it holds the events of each page load, each from its own `session` line, but the input record and the kept planes of the last page load only. When the tab's log ran full, the oldest lines went; the file then says how many, and keeps the first line of the last page load.

## The three commands

`<session>` is a session's folder, a downloaded file, or `latest`, the newest session in `$XDG_STATE_HOME/paperplane/sessions`.

**`paperplane --journal-summary <session>`** prints the timeline: one line per event that matters, with the time of day, the seconds since the start and the frame number; then how the session ended, and totals. A line the file holds damaged, or cut by a crash, is left out, and a `NOTE:` line at the top says which, and between which frames. `NOTE:` lines also say how many lines a browser dropped when its log ran full, which kept planes no line names (the program was killed right after it wrote them), and which kept planes the log names but the session lacks. Folds are named by the row of the step list the player sees: a fold made with Mirror on is one row ("Valley folds, both sides"), though the program holds two steps. A slider of the Shape step that moved is named by its label, with its value ("shape set: Wing angle 150.0°"); a save, rename, duplicate or delete by the plane's name and id ("delete \"Glider\" (d64b…)"). Slow frames close together make one line. A browser file after a reload gets one block per page load. A session recorded headless (`tests/journal_events.rs`, `record_a_session_for_the_recipe`):

```text
Session of 2026-12-11T02:33:43+01:00: Paperplane 0.1.0 (commit 6513b62c15fc) on headless, journal full, format 4.

Timeline: time of day, seconds since the start, frame.
02:33:43       0.0 s  #0       started with the gallery's classic_dart
02:33:43       0.0 s  #0       screen: Gallery
02:33:43       0.2 s  #10      opened the gallery's blank_sheet
02:33:43       0.2 s  #10      screen: Fold
02:33:45       2.4 s  #147     line on the unfolded sheet: Plain fold, Tuck, Inside reverse fold grey (Needs a flap folded in two, the line across its fold.), ...
02:33:45       2.8 s  #168     row 1 made: Valley folds, both sides
02:33:46       6.1 s  #365     line after row 1 refused: "No flaps on the other side match this fold. Switch Mirror off to fold one side only."; planes/0003-refused.ron
02:33:49      13.5 s  #811     screen: Throw
02:33:50      15.7 s  #941     throw 1: 6.00 m/s, 10.0° up, 0.0° across, nose 5.0°, bank 0.0° (Exact, Stiff paper); planes/0004-throw-1.ron
02:33:51      18.4 s  #1101    throw 1 ended: 2.57 m in 2.14 s; "Looped."
...
02:34:03      40.2 s  #2412    throw 3 ended: 2.57 m in 2.14 s; "Looped."
02:34:08      52.2 s  #3131    save "My plane"
02:34:08      52.2 s  #3131    saved as "My plane" (bdd732262feb6e95)
02:34:08      52.2 s  #3131    plane named "My plane"
02:34:08      52.2 s  #3131    notice: "Saved “My plane” in My planes."
02:34:09      54.2 s  #3253    the program closed

End: the program closed in order at 02:34:09, frame 3253.
Totals: 1 fold made, 0 changed, 0 removed, 1 line refused; 3 throws, 3 landed; 1 notice; 0 GPU events; 0 panics; 0 warnings or errors; 0 slow frames (longest 0 ms).
```

The end line says how the session ended: "the program closed in order", "the program panicked", or "none recorded": the log stops there because the program was killed or crashed, or it still runs. A format 1 log never wrote an end; its end line says "not known". "SESSION LOG INCOMPLETE from here" marks where a file of the session could not be written. (A headless or random player runs faster than a person, so its clock times bunch up; in a real session they spread out.)

**`paperplane --journal-pictures <session> --out <folder> --at <moment> [--at <moment> ...]`** replays the input record into a fresh core with the GPU and writes a picture of the window at each moment. A moment is `throws` (the end of every throw: `throw-K.png`; throws of a series that ended in the same frame share one picture, named after all of them, such as `throws-2-to-4.png`, and a note says so), a frame number such as `924`, or a time of day `HH:MM` or `HH:MM:SS` (the first frame at that time: the frame of the first event of that second, or, without one, counted on from the last event before it in the program's own clock). A session past midnight finds its times; a time of day the session met twice, because the clock was set back, gets one picture for each, `at-HH-MM-SS-1.png` and `-2`, and a note names both frames. It needs the input record (mode `full`) and a GPU. It prints the files it wrote. As it replays, it compares the events the replay writes with the recorded ones. Where the log is known to miss lines (a damaged line, the head a browser dropped), the replay goes on to the next recorded line, a note says where, and the pictures stay reliable. Where they differ, the replay has left the session (another build, or a record that lost something): it says so on stderr with the frame and what differs, names the pictures from there on `*-unreliable.png`, stops, and exits with 1; `--even-if-diverged` replays on. It also warns when the session was recorded by another commit than the one that replays it.

```text
$ paperplane --journal-pictures latest --out pictures --at 2412 --at 365
pictures/frame-000365.png
pictures/frame-002412.png
```

**`paper-cli --program <planes/NNNN-throw-K.ron> <options>`** throws a kept plane again without the interface. The options are in the file's header and in the `thrown` event (`settings`).

For anything else, `jq` reads the event log: `jq -c 'select(.kind == "fold_refused")' events.jsonl` lists the refused lines with their error and kept file.

## How to find the moment a comment talks about

1. Find the session. If the comment came with a downloaded file, that file is the session. Natively, take the folder whose name is the day and start time of the comment's session; `latest` is the newest.
2. Run `paperplane --journal-summary <session>`. Read the `NOTE:` lines at the top and the `End:` line at the bottom first: they say whether lines are missing and how the session ended.
3. Find the moment in the timeline:
   - by the time of day ("about 21:30" is the column on the left);
   - by the throw ("the third throw" is the line `throw 3`; throws count from the start of the session, the throws of a series included, so after a series "the third throw" may be another number: count the `throw` lines the comment means);
   - by a fold ("the second fold" is the line `row 2 made`, the row the step list shows; a refused line is `line after row N refused`);
   - by what the program said (a `notice:` line holds the sentence the player read).
4. Note the frame number of that line (the `#` column). Use it, not the time of day, for pictures: a second holds many frames, and `--at HH:MM:SS` takes the first of them, which may come before the moment.
5. If the comment is about a picture ("it looked wrong"), run `paperplane --journal-pictures <session> --out <folder> --at <frame>`, with a frame a few before it and one about 10 after it, and look at the pictures. If it says that the replay left the session, the pictures from that frame on do not show what the player saw.
6. If the comment is about a fold, open the kept file the line names (`planes/NNNN-refused.ron` or `-rest.ron`) with `paperplane --program <file>`. The header of a refused file says how to meet the refusal again. The `fold_refused` event holds the engine's error and the steps; `line_offered` holds the moves the list "What the line does" showed and why each grey one was grey.
7. If the comment is about a flight, run the `paper-cli` call in the header of the throw's kept file (`planes/NNNN-throw-K.ron`) in the Paperplane repository, with `SESSION` replaced by the session's folder; it lands where the `landed` event says.
8. If the summary shows nothing at that moment, read the events around the frame with `jq 'select(.frame >= F - 120 and .frame <= F + 60)' events.jsonl`: presses, keys and typed text are there.
