# Session journal

What the program writes down about a session, so that a later reader can find the moment of a complaint, see what the player did and what the program answered, and play the session again without a window. Requested by the owner on 2026-12-10 (request 45): "sufficient logging of interactions and internals, so that you can later understand what I did when I give you my feedback".

The reader we design for is a coding session days later, with feedback such as "the third throw of my own plane flipped over" or "the fold line jumped when I dragged near the corner on my phone". From the journal alone it must (a) find that moment, (b) see what the player did and what the program answered, and (c) reproduce it, best by replaying the session through the core without a window and looking at pictures.

Decisions on this page:

- [D63: One journal per session in three layers](#d63-one-journal-per-session-in-three-layers)
- [D64: The input record holds every call into the core](#d64-the-input-record-holds-every-call-into-the-core)
- [D65: The journal stays on the machine and cleans up after itself](#d65-the-journal-stays-on-the-machine-and-cleans-up-after-itself)

Related: the core knows no clock and no window ([D4](README.md#d4-pure-core-and-thin-shell)); the store and its siblings at the edge ([D51](../interface/saving.md#d51-a-saved-plane-is-an-id-in-a-small-store)); the plane in work is kept by itself ([D52](../interface/saving.md#d52-the-plane-in-work-is-kept-by-itself)). The code is in `crates/paper-app/src/journal/`; its use is in the [paper-app README](../../crates/paper-app/README.md#session-journal).
Back to the [architecture page](README.md) or the [docs index](../README.md).

## Terms

| Term | Meaning |
|---|---|
| **Session** | One run of the program, from start to close or reload. |
| **Journal** | Everything written about one session. The player reads it as "session log". |
| **Event** | One line of the event log: a thing that happened, with the time since the session started and the frame number. |
| **Kept state** | A file with the fold program at a moment that matters: when it came to rest after a change, at every throw, at every mark. |
| **Input record** | The list of every call from outside into the core (`Core`), with what it carried. One line per call. |
| **Feed** | One line of the input record: a frame's input, a picture the shell rendered, an answer of the store, and so on. |
| **Replay** | Running a fresh core on the input record of a session, without a window. |
| **Mark** | A moment the player flags ("this looked wrong"), with an optional note. |
| **Sink** | Where a journal goes: a folder natively, memory in the browser and in tests. |

## D63: One journal per session in three layers

**Decision.** Each session has one journal with three layers, written through one handle (`journal::Journal`). The handle is cheap to clone, and a journal that is off costs one branch per call.

1. **Events, typed.** One enum, `journal::Event`. Each line of the event log is an `Entry`: `t` (seconds since the first frame), `frame` (its number) and the event, written as one JSON object with a `kind` field, so that `jq 'select(.kind == "landed")'` finds every landing.
2. **Kept states.** The fold program as a RON file whenever it changed and came to rest, at every throw, and at every mark. The file is a bare fold program with a comment header: the program opens it with `--program` or "Open a file", and `paper-cli --program` flies it. A throw's file names in its header the exact `paper-cli` call that throws it again.
3. **The input record.** See [D64](#d64-the-input-record-holds-every-call-into-the-core).

Marks write an event, a picture of the frame as shown, and a kept state.

**What the events hold.**

| Group | Events |
|---|---|
| Session | `session` (version, commit, platform, journal mode, start time in UTC), `graphics` (API, adapter, software or not), `window` (size in pixels and pixels per point, at the start and after every change) |
| The player | `opened` (a plane: preset, blank sheet, saved plane or file), `screen` (gallery, Fold, Shape, Throw), `pressed` (a control by its test name, and where), `key`, `typed` (text typed into a field), `fold_made`, `fold_changed`, `folds_removed`, `fold_undone`, `fold_redone`, `fold_refused` (the step, the sentence, the pointer's place), `shape_settled` (the shape once a slider is let go), `thrown` (every setting of the throw and its kept state), `landed` (distance, time, the result card's sentence), `series_started`, `series_ended`, `throw_mode`, `named` (the name in the top bar), `shelf` (save, save as a copy, to a file, rename, duplicate, delete, open a file), `answered` (a dialog and the answer), `mark` (note, picture, kept state) |
| The program | `notice` (every sentence of the notice strip, exactly as shown), `gpu` (out of memory, lost, refused, reconnected, gave up), `lightened`, `store_failed`, `slow_frame` (the frame's cost), `panic` (message and place), `log` (a record of the `log` facade: level, target, message), `trouble` (the journal itself could not write) |

**Illegal records.** A `landed` event needs a `ThrowNumber`, which only `Journal::thrown` hands out and which `Journal::landed` takes by value: no landing without its throw, and no throw that lands twice. The time and the frame of an entry are set by the journal, never by a caller. A removal of fold steps counts at least one step (`NonZeroUsize`).

**Most events are derived, not emitted.** `journal::Observer` compares what the core shows after a frame with what it showed after the frame before, through the core's public getters: the screen, the plane's source and fold program, the shape, the throw screen's phase and result card (`ThrowStage::told`), the name in the top bar, the notice strip, the control under a click. So the screens need no journal calls for these, and a new code path that changes the plane cannot forget to log it. What no getter shows (a refused fold and its reason, undo as opposed to delete, the throws of a series one by one, a dialog's answer) the code that knows it emits.

**Time.** `t` is the sum of the frames' `dt` since the first frame: the program's own clock, which the window measures and the input record keeps. A replay therefore writes the same `t` for every event. The start time in UTC stands once, in the `session` event; the folder of a session carries it in its name.

**The `log` facade.** A logger (`journal::logger`) turns records of the `log` crate into `log` events: from our crates (`paper_*`) at `Info` and above, from dependencies at `Warn` and above, such as wgpu's warnings. Without a journal it writes nothing; natively it also prints errors to stderr as before.

**Rejected.** Free text lines (`println!`-style): a reader cannot select by kind, and nothing keeps a throw and its result together. A log of every frame's state: large, and the input record reproduces it exactly. Emitting every event from the screens: every screen would carry the journal, and any path that forgot to call it would be silent.

## D64: The input record holds every call into the core

**Decision.** The input record lists, in order, every call that the shell makes into the core and everything that enters the core from outside, one feed per line (JSON Lines). A replay feeds the same calls into a fresh `Core`. On the same build it reaches the same state, frame by frame.

| Feed | What it carries |
|---|---|
| `opening` | How the program started: the gallery, or a plane (a preset by id, or a file's name and text) in a step; whether the sheet was open. |
| `frame` | The frame's input: size in pixels, pixels per point, `dt`, touch, and of egui's `RawInput` the time, the predicted `dt`, the focus, the modifiers, the safe-area insets, the largest texture side, the system theme and every input event. |
| `graphics`, `lighten`, `out_of_memory`, `gpu_replaced` | What the window tells the core about the GPU. |
| `picture` | What became of the gallery picture the last frame asked for: a texture, or the GPU's error. |
| `attach_storage` | The seed of the ids of new saved planes (D51), whether the plane in work is restored, and the places of the store and of the plane files. |
| `store`, `files` | Each answer of the store and of the plane files, in the order the core asked: a text read, a write that failed, the files listed, a file picked in the browser with its text. |
| `keep_now`, `open_file` | The window's call before it closes or hides; a file dropped onto the window, with its text. |

**What stood in the way, and what we did.**

| Source of difference | Where | Handled by |
|---|---|---|
| Wall-clock time | egui's `RawInput::time`, the window's `dt` | Both recorded per frame. The core reads no clock (D4). |
| The seed of new plane ids | `window::seed`, from the clock | Recorded in `attach_storage`. |
| What the store and the files hold, and their errors | Another tab, the disk, the player's files | Each answer is recorded (`journal::TapedStore`, `TapedFiles`) and played back (`PlayedStore`, `PlayedFiles`). |
| Pictures of the gallery | The window renders them after a frame and hands them back | The outcome is recorded; a replay without a GPU hands back the same texture id, one with a GPU renders its own. |
| Random numbers | The throw's error of the arm | Seeded from the number of throws (`throw_stage::settings::released`): replays as is. |
| Hash maps | `core::Withheld::keys_down`, egui's maps | Moved, not iterated, or seeded with fixed keys by egui (`ahash` with `no-rng`). |
| The renderer's picture | Pixels never feed back into the core | Nothing to do. |
| egui events the shells never send | `PasteImage`, AccessKit requests | Recorded as `unrecorded` with their kind; a replay reports them. |

**Format: JSON Lines.** One feed per line, like the event log: a cut file reads to its last whole line, `jq` and a person can read it, and `serde_json` is already in the build. Key names are spelled out once per line; at about 200 to 400 bytes per frame with input, a ten-minute session of constant mouse movement takes about MEASURE MB, and the window draws nothing while nothing happens. A binary format would be a third of that and need a new crate; the size does not justify it.

**Not the random player's `Action`.** An action ("drag from this landmark to that one") is resolved against the frame it runs in; a feed is the input that resulted. The random player draws what to do; the input record keeps what was done. Two concepts, two types.

**The test.** `tests/journal_replay.rs` plays a session through the core (a fold, the Shape step, a throw, a save), records it, replays the record into a fresh core, and compares after every frame: the screen, the fold program, the throw state, the result card, the notice, the plane's name, every text drawn and the scene.

**Rejected.** Recording only the program's states: the complaint is often about the way there ("the line jumped while I dragged"). Recording only egui's events: the store, the files, the pictures and the GPU would be missing, and a replay would drift at the first saved plane.

## D65: The journal stays on the machine and cleans up after itself

**Decision.** Natively the journal is on by default during the testing phase, events and input both. `--journal off|events|full` and the environment variable `PAPERPLANE_JOURNAL` override it. The browser keeps the event log always and the input record only with `?journal=full`. The headless runner, the tests and the random player journal nothing unless a test asks for a memory sink. No code path sends a journal anywhere: the folder sink writes files, the browser sink writes `sessionStorage` and offers a download the player starts. Typed text is recorded, such as a plane's name; the `session` event says so.

**Natively.** A folder per session:

```text
$XDG_STATE_HOME/paperplane/sessions/        (else ~/.local/state/paperplane/sessions)
    latest                                  the name of the newest session's folder
    2026-12-10T14-03-22Z/
        events.jsonl                        the event log
        input.jsonl                         the input record (mode "full")
        marks/0001.png                      the frame as shown at mark 1
        planes/0003-rest.ron                kept states
        planes/0004-throw-1.ron
```

Windows: `%LOCALAPPDATA%\Paperplane\sessions`; macOS: `~/Library/Logs/Paperplane/sessions`. `latest` is a text file, not a link, because Windows makes links only with extra rights.

- **Never blocking a frame.** The frame only puts a value on a channel. A writer thread turns it into JSON, appends it, and writes pictures and kept states. It flushes at least once a second and on `Journal::flush`.
- **A crash loses at most the last second.** Lines are appended whole and the files are only appended to, so a killed program leaves a file that reads to its last whole line; the reader (`journal::read`) skips a cut last line. A panic writes its event and flushes before the program ends. Pictures and kept states go to a temporary name and are renamed when whole.
- **Old sessions go.** At the start the program removes the oldest sessions beyond `KEEP_SESSIONS` (MEASURE) and beyond `KEEP_BYTES` (MEASURE) in all, never the one that starts. The decision is a pure function (`journal::retention`); the folder is read and changed at the edge.

**In the browser.** The event log lives in a ring in memory of `RING_BYTES` (MEASURE), oldest lines out first, and is copied to `sessionStorage` at most every two seconds and when the page hides. `sessionStorage` survives a reload of the tab and has a quota of its own, apart from `localStorage`, where the saved planes are; MEASURE. The input record, with `?journal=full`, stays in memory up to `INPUT_BYTES` (MEASURE) and then stops with a `trouble` event: a record without its start cannot be replayed, so it is not a ring. `Journal::download` gives the whole session as one file of JSON Lines (events, input, marks' kept states) for the player to send.

**The reader's tool.** `journal::read` reads a session folder or a downloaded file; `journal::summary` turns it into a short timeline (opened X, 7 fold steps, 2 refusals, 3 throws with results, marks with notes, faults); `journal::replay` plays its input record into a fresh core and, given a GPU, writes a picture at every mark and at the end of every throw, or at a given frame or time.

**Rejected.** `localStorage` for the browser's ring: it shares its quota with the saved planes, and a full journal would make "Save" fail. IndexedDB: asynchronous, so a write started while the page hides may never finish (the same reason as in [D52](../interface/saving.md#d52-the-plane-in-work-is-kept-by-itself)). Sending reports to a server: nothing leaves the machine.

## Words

The player reads "session log". Proposed texts for part 2:

| Where | Text |
|---|---|
| Menu | "Mark this moment", "Session log" |
| Mark dialog | "Mark this moment" / "What looks wrong? (optional)" / "Mark" / "Cancel" |
| After a mark (notice strip) | "Marked. The session log keeps this moment." |
| About panel, natively | "Session log: {folder}" with "Show the folder" |
| About panel, browser | "Session log: kept in this tab" with "Download the session log" |
| About panel, off | "Session log: off" |

## Part 2

PART2-LIST
