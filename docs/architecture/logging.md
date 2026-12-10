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
| **Event** | One line of the event log: a thing that happened, with the time since the session started, the frame number and the time of day. |
| **Kept state** | A file with the fold program at a moment that matters: when it came to rest after a change, and at every throw. |
| **Input record** | The list of every call from outside into the core (`Core`), with what it carried. One line per call. |
| **Feed** | One line of the input record: a frame's input, a picture the shell rendered, an answer of the store, and so on. |
| **Replay** | Running a fresh core on the input record of a session, without a window. |
| **Sink** | Where a journal goes: a folder natively, memory in the browser and in tests. |
| **Recorder** | `journal::Recorder`: stands between a shell and the core, writes each call into the input record and forwards it. |
| **Observer** | `journal::Observer`: compares what the core shows after a frame with the frame before and writes the events that follow. |

## D63: One journal per session in three layers

**Decision.** Each session has one journal with three layers, written through one handle (`journal::Journal`). The handle is cheap to clone, and a journal that is off costs one branch per call.

1. **Events, typed.** One enum, `journal::Event`. Each line of the event log is an `Entry`: `t` (seconds since the first frame), `frame` (its number), `clock` (the time of day on the player's clock, such as `14:30:12`) and the event, written as one JSON object with a `kind` field, so that `jq 'select(.kind == "landed")'` finds every landing.
2. **Kept states.** The fold program as a RON file whenever it changed and came to rest (no button, finger or key down for half a second), and at every throw. The file is a bare fold program with a comment header: the program opens it with `--program` or "Open a file", and `paper-cli --program` flies it. A throw's file names in its header the exact `paper-cli` call that throws it again.
3. **The input record.** See [D64](#d64-the-input-record-holds-every-call-into-the-core).

No marks. 2026-12-10: the owner decided against a key or menu entry that marks a moment ("Dont need the marks... good logs are enough, i will record my comments separately"); his comments live outside the program and name a moment by the time of day or by what he did ("the third throw"). Do not add marks back without asking him.

**What the events hold.**

| Group | Events |
|---|---|
| Session | `session` (version, commit, platform, journal mode, local start time with its offset from UTC, whether typed text is recorded), `graphics` (API, adapter, software or not), `window` (size in pixels and pixels per point, at the start and after every change) |
| The player | `opened` (a plane: preset, blank sheet, saved plane or file), `saved_as` (the plane in work, unchanged, is now a saved plane), `screen` (gallery, Fold, Shape, Throw), `pressed` (a control by its test name, and where), `key`, `typed` (text typed into a field), `fold_made`, `fold_changed`, `folds_removed`, `fold_undone`, `fold_redone`, `fold_refused` (the step, the sentence, the pointer's place), `shape_settled` (the shape once a slider is let go), `thrown` (every setting of the throw and its kept state), `landed` (distance, time, the result card's sentence), `series_started`, `series_ended`, `throw_mode`, `named` (the name in the top bar), `shelf` (save, save as a copy, to a file, rename, duplicate, delete, open a file), `answered` (a dialog and the answer) |
| The program | `notice` (every sentence of the notice strip, exactly as shown), `gpu` (out of memory, lost, refused, reconnected, gave up), `lightened`, `store_failed`, `slow_frame` (the frame's cost), `panic` (message and place), `log` (a record of the `log` facade: level, target, message), `trouble` (the journal itself could not write) |

**Illegal records.** A `landed` event needs a `ThrowNumber`, which only `Journal::thrown` hands out and which `Journal::landed` takes by value: no landing without its throw, and no throw that lands twice. The time and the frame of an entry are set by the journal, never by a caller. A removal of fold steps counts at least one step (`NonZeroUsize`).

**Most events are derived, not emitted.** `journal::Observer` compares what the core shows after a frame with what it showed after the frame before, through the core's public getters: the screen, the plane's source and fold program, the shape, the throw screen's phase and result card (`ThrowStage::told`), the name in the top bar, the notice strip, the control under a click. So the screens need no journal calls for these, and a new code path that changes the plane cannot forget to log it. What no getter shows (a refused fold and its reason, undo as opposed to delete, the throws of a series one by one, a dialog's answer) the code that knows it emits.

**Time.** Each entry carries three times. `t` is the sum of the frames' `dt` since the first frame: the program's own clock, which the window measures and the input record keeps, so a replay finds every event at the same `t`. `frame` counts the frames. `clock` is the local time of day when the entry was written, because a player's notes say "about 14:30". The `session` event holds the local start with its offset from UTC, and the session's folder is named by the local start. The offset comes from the system's zone file natively (`$TZ` or `/etc/localtime`) and from the browser's `Date`; on Windows the program uses UTC and the `session` event says so with an offset of 0.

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

**Who writes it.** The core stays without a journal (D4). A `Recorder` takes the place of the core for the shell: it has one method per entry point of the core (`frame`, `picture_ready`, `set_graphics`, `attach_storage` and the rest), writes the call as a feed and calls the core. `attach_storage` wraps the platform's store and files in `TapedStore` and `TapedFiles`, which write each answer as a feed and each failure of the store as a `store_failed` event.

**What stood in the way, and what we did.**

| Source of difference | Where | Handled by |
|---|---|---|
| Wall-clock time | egui's `RawInput::time`, the window's `dt` | Both recorded per frame. The core reads no clock (D4). |
| The seed of new plane ids | `window::seed`, from the clock | Recorded in `attach_storage`. |
| What the store and the files hold, and their errors | Another tab, the disk, the player's files | Each answer is recorded (`journal::TapedStore`, `TapedFiles`) and played back (`PlayedStore`, `PlayedFiles`). |
| Pictures of the gallery | The window renders them after a frame and hands them back | The outcome is recorded; a replay without a GPU hands back the recorded texture id, one with a GPU renders its own. |
| Random numbers | The throw's error of the arm | Seeded from the number of throws (`throw_stage::settings::released`): replays as is. |
| Hash maps | `core::Withheld::keys_down`, egui's maps | Moved, not iterated, or seeded with fixed keys by egui (`ahash` with `no-rng`). |
| The renderer's picture | Pixels never feed back into the core | Nothing to do. |
| egui events the shells never send | `PasteImage`, AccessKit requests | Recorded as `unrecorded` with their kind; a replay reports them. |

**Format: JSON Lines.** One feed per line, like the event log: a cut file reads to its last whole line, `jq` and a person can read it, and `serde_json` is already in the build. Key names are spelled out once per line. Measured (`tests/journal_folder.rs`, ignored test, release build): a frame with one pointer movement takes about 186 bytes, so ten minutes of pointer movement in every frame at 60 frames per second take 6.7 MB; the event log of that minute was under 1 kB. The window draws nothing while nothing happens, so a real session is smaller. A binary format would be a third of that and need a new crate; the size does not justify it.

**Not the random player's `Action`.** An action ("drag from this landmark to that one") is resolved against the frame it runs in; a feed is the input that resulted. The random player draws what to do; the input record keeps what was done. Two concepts, two types.

**The test.** `tests/journal_replay.rs` plays a session through the core (a blank sheet from the gallery, a fold, a hinge in the Shape step, a throw until it lands, a save), records it, replays the record into a fresh core, and compares after every frame: the screen, the fold program, the throw state, the result card, the notice, the plane's name, every text drawn and the scene. All 1041 frames agree, and the replay asks no question the record cannot answer. No change to the shells was needed for this.

**Rejected.** Recording only the program's states: the complaint is often about the way there ("the line jumped while I dragged"). Recording only egui's events: the store, the files, the pictures and the GPU would be missing, and a replay would drift at the first saved plane.

## D65: The journal stays on the machine and cleans up after itself

**Decision.** Natively the journal is on by default during the testing phase, events and input both. `--journal off|events|full` and the environment variable `PAPERPLANE_JOURNAL` override it. The browser keeps the event log always and the input record only with `?journal=full`. The headless runner, the tests and the random player journal nothing unless a test asks for a memory sink. No code path sends a journal anywhere: the folder sink writes files, the browser sink writes `sessionStorage` and offers a download the player starts. Typed text is recorded, such as a plane's name; the `session` event says so.

**Natively.** A folder per session:

```text
$XDG_STATE_HOME/paperplane/sessions/        (else ~/.local/state/paperplane/sessions)
    latest                                  the name of the newest session's folder
    2026-12-10T15-03-22/                    the local start; "-2" for a second one in the same second
        events.jsonl                        the event log
        input.jsonl                         the input record (mode "full")
        planes/0003-rest.ron                kept states
        planes/0004-throw-1.ron
```

Windows: `%LOCALAPPDATA%\Paperplane\sessions`; macOS: `~/Library/Logs/Paperplane/sessions`. `latest` is a text file, not a link, because Windows makes links only with extra rights.

- **Never blocking a frame.** The frame only puts a value on a channel. A writer thread turns it into JSON, appends it, and writes kept states. It flushes at least once a second and on `Journal::flush`. Measured with the Classic dart in the Fold step and the pointer moving in every frame, release build: a frame took 0.600 ms without the journal and 0.618 ms with the folder sink in mode "full", so the journal costs about 0.02 ms per frame, observer included.
- **A crash loses at most the last second.** Lines are appended whole and the files are only appended to, so a killed program leaves a file that reads to its last whole line; the reader (`journal::read`) skips a cut last line. A panic writes its event and flushes before the program ends. Kept states go to a temporary name and are renamed when whole (the store's `write_atomically`).
- **Old sessions go.** At the start the writer removes the oldest sessions beyond `KEEP_SESSIONS` (30) and beyond `KEEP_BYTES` (512 MiB) in all, never the one that starts, and only folders whose name is a session's. At the measured 6.7 MB for ten minutes of constant pointer movement, 512 MiB hold more than twelve hours of such sessions, so the count is the usual limit. The decision is a pure function (`journal::retention`); the folder is read and changed at the edge.

**In the browser.** The event log lives in a ring in memory of `RING_BYTES` (1 MiB, several thousand events), oldest lines out first, and is copied to `sessionStorage` at most every two seconds (`SAVE_EVERY`) and when the page hides. `sessionStorage` survives a reload of the tab and is counted apart from `localStorage`, where the saved planes are (measured on 2026-12-10 in headless Chromium, Firefox and WebKit: with `localStorage` filled to its limit of 5 MiB, `sessionStorage` still took another 5 MiB). The input record, with `?journal=full`, stays in memory up to `INPUT_BYTES` (32 MiB) and then stops with a `trouble` event: a record without its start cannot be replayed, so it is not a ring. The last 100 kept states (`KEPT_FILES`) stay in memory. `journal::browser::download` gives the whole session as one file of JSON Lines, in sections (events, input, kept states), for the player to send.

**The reader's tool.** `journal::read` reads a session folder or a downloaded file. `journal::summary` turns its events into a short timeline: one line per event that matters, with the time of day, the seconds since the start and the frame; fold steps and throws by their numbers ("fold step 3 made", "throw 3 ended: 4.20 m in 1.31 s"), so "the third throw" or "about 14:30" is found at once; totals at the end. `journal::replay` plays the input record into a fresh core; `replay::pictures` does so with a GPU and writes a picture at the end of every throw, at a frame by its number, or at a time of day the caller gives. Presses, keys and the kept states stay in the event log for `jq`.

**Rejected.** `localStorage` for the browser's ring: it shares its quota with the saved planes, and a full journal would make "Save" fail. IndexedDB: asynchronous, so a write started while the page hides may never finish (the same reason as in [D52](../interface/saving.md#d52-the-plane-in-work-is-kept-by-itself)). Sending reports to a server: nothing leaves the machine.

## Words

The player reads "session log". Proposed texts for part 2:

| Where | Text |
|---|---|
| Menu | "Session log" |
| About panel, natively | "Session log: {folder}" with "Show the folder" |
| About panel, browser | "Session log: kept in this tab" with "Download the session log" |
| About panel, off | "Session log: off" |

## Part 2

Part 1 built the journal and its tests; no session writes one yet. Part 2 wires the shells and the screens. Each item names the file, the place and the change.

**The shells.**

1. `src/cli.rs`
   - `Options`: a field `journal: Option<journal::Mode>`, read from `--journal off|events|full` with `Mode::parse`; the help text names `PAPERPLANE_JOURNAL`.
   - `Options::start` (line 222): build a `journal::feed::Opening` from `plane`, `step` and `sheet` (`Start::Gallery` when neither plane nor step is given, else `Start::Plane` with `OpeningPlane::Gallery { id }` or `OpeningPlane::File { name, text }`) and return `opening.core()` together with the opening, so that the opening the journal writes and the core that starts cannot differ. Restoring (`App::start`) keeps its path; the opening is then `Start::Gallery`.
   - The reader's flags: `--journal-summary <session folder or file>` prints `journal::summary::summary`; `--journal-pictures <session> --out <folder> [--at throws|<frame>|<HH:MM[:SS]>]...` calls `journal::replay::pictures`. `latest` stands for the newest session.
2. `src/lib.rs`, `run` (line 39) and `report_panics` (line 102)
   - Before the window: `let mode = Mode::native(options.journal, std::env::var("PAPERPLANE_JOURNAL").ok().as_deref())?;` then `journal::folder::open(mode, &journal::folder::sessions_folder(std::env::var_os)?)`; a failure writes one line to stderr and goes on with `Journal::off()`.
   - `journal::logger::install(journal.clone())`.
   - The panic hook holds a clone of the journal and calls `journal.panicked(message, place)` before its own report.
   - The `--screenshot` path journals nothing.
3. `src/window.rs`
   - The window's state holds a `journal::Recorder` beside the `Core`. Every call into the core goes through it: `Drawing::new` (lines 102, 104: `set_graphics`, `gpu_replaced`) takes `&mut Recorder`; line 235 `recorder.frame`; 272 `recorder.picture_ready`; 319 `recorder.lighten`; 321 `recorder.tell_out_of_memory`; 534, 539, 585, 590 `recorder.keep_now` followed by `journal.flush()`; 595 `recorder.open_file`.
   - Line 466: `platform_storage` (lines 614 and 634) returns the store, the files and the place instead of a finished `Storage`; the window calls `recorder.attach_storage(core, store, files, place, seed(), restore)`. `Library::new` then has one caller, inside the recorder.
   - The opening from `cli.rs` goes to `recorder.open` before the first frame.
   - The match on `Reaction` (around line 315) emits `Event::Gpu { fault }`: `OutOfMemory`, `Lost`, `Refused`, `SurfaceLost`, `GaveUp`, with the GPU's message.
   - `Journal::frame_done` runs after the frame is presented, not after `Core::frame`, so that a slow frame counts the drawing too: the recorder gets a method `frame_drawn` and `frame` stops calling `frame_done`.
   - At the end of the event loop: `journal.flush()`.
4. `src/web.rs`
   - At the start: `Mode::browser(<the URL parameter "journal">)`, `journal::browser::open(mode)`, `logger::install`, the panic hook as natively.
   - `pagehide` and `visibilitychange` to hidden: `journal.flush()` (where the window already calls `keep_now`).
   - The browser test interface gets `sessionLog()`, which returns `journal.whole()`, so that `web-tests/` can check the browser sink.

**The core and the screens.** The core stays without a journal (D4). What only a screen knows it returns as data: `FrameOutput` gets a field `noted: Vec<journal::Noted>`, a new enum in `journal/` with `Noted::Event(Event)` for every kind but `thrown` and `landed`, and `Noted::SeriesThrow { params, landing }`, which the recorder turns into `Journal::thrown` and `Journal::landed`, so that no screen can make a `ThrowNumber`. `Recorder::frame` emits them after the frame.

5. `src/core.rs`
   - `FrameOutput.noted`, filled from what the screens return.
   - The menu (around line 779, `app-menu`): an entry "Session log" (`menu-session-log`). Natively it opens the sessions folder; in the browser it downloads the session (`journal::browser::download`). The core returns the wish as a shell request in `FrameOutput.platform`, like opening the plane folder; the core gets the folder's name through a new `Core::set_session_log(Option<String>)` for the About panel.
   - The About panel: the line from "Words" below.
6. `src/core/saving.rs`: "Save", "Save as a copy" and "Save to a file" note `Shelf { action: Save | SaveAsCopy | SaveToFile }` when the player asks, whatever the outcome; the outcome follows as `saved_as` (derived) or as a notice.
7. `src/fold_stage/mod.rs`, `undo` (line 603) and `redo` (609): note `FoldUndone` and `FoldRedone`. The derived `folds_removed` or `fold_made` follow in the same frame.
8. `src/fold_stage/folding.rs` and `propose.rs`: when the reason card first shows a refusal (`reason_card`, line 943; `propose::refusal`, line 473), note `FoldRefused { step, reason, at }` with the sentence of `fold_stage::text::refused_fold` and the pointer's place; once per refusal, not per frame (the screen keeps the last refusal it noted). `settle.rs` (`refused`, line 210) the same for a refused shape.
9. `src/throw_stage/mod.rs`, `series` (line 1204): every throw of a series notes `Noted::SeriesThrow` with its `ThrowParams` and the landing. Today the observer sees the series' start and end only.
10. `src/gallery/mod.rs`: rename, duplicate, delete and "Open a file" note `Shelf { action }` with the plane's id; every dialog notes `Answered { dialog, answer }` with the dialog's test name.
11. `src/storage/`: nothing more; part 1 made `folder::write_atomically` and `browser::download` visible to the crate.
12. `src/random_play/`: nothing; it journals nothing (D65).

**Tests of part 2.** `web-tests/`: one test with `?journal=full` that folds, reloads, and checks that `sessionLog()` still holds the events from before the reload. `tests/shell.rs`: `--journal off` writes no folder (into a temporary `XDG_STATE_HOME`). A test of each noted event through its screen.
