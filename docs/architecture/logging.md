# Session journal

What the program writes down about a session, so that a later reader can find the moment of a complaint, see what the player did and what the program answered, and play the session again without a window. Requested by the owner on 2026-12-10 ([request 45](../REQUESTS.md#r45)): "sufficient logging of interactions and internals, so that you can later understand what I did when I give you my feedback".

The reader we design for is a coding session days later, with feedback such as "the third throw of my own plane flipped over" or "the fold line jumped when I dragged near the corner on my phone". From the journal alone it must (a) find that moment, (b) see what the player did and what the program answered, and (c) reproduce it, best by replaying the session through the core without a window and looking at pictures.

Decisions on this page:

- [D63: One journal per session in three layers](#d63-one-journal-per-session-in-three-layers)
- [D64: The input record holds every call into the core](#d64-the-input-record-holds-every-call-into-the-core)
- [D65: The journal stays on the machine and cleans up after itself](#d65-the-journal-stays-on-the-machine-and-cleans-up-after-itself)
- [D78: No file of a session holds the home folder](#d78-no-file-of-a-session-holds-the-home-folder)
- [D81: The browser keeps its event log in pieces](#d81-the-browser-keeps-its-event-log-in-pieces)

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
| Session | `session` (the log's `format`, version, commit with `-dirty` for a build with uncommitted changes, platform, journal mode, local start time with its offset from UTC, whether typed text is recorded), `graphics` (API, adapter, software or not), `window` (size in pixels and pixels per point, at the start and after every change), `ended` (the program closed in order; a session without it was killed, crashed or still runs) |
| The player | `opened` (a plane: preset, blank sheet, saved plane or file), `saved_as` (the player saved the plane in work with "Save" or "Save as a copy"), `screen` (gallery, Fold, Shape, Throw), `pressed` (the control a press began on, by its test name, and where it began; `<name>-beside` for a press beside a dialog or the menu called `<name>`, which closes it), `key` (also in a frame that types text, for a key that types nothing, such as Ctrl+A), `typed` (text typed into a field), `fold_made`, `fold_changed`, `folds_removed` (each with the `row` of the step list the player sees: its number and its label), `fold_undone`, `fold_redone`, `line_offered` and `fold_refused` (with `after_row`, the row the line follows; `fold_refused` also says which `part` was refused: the fold, its mirror image, or that it has none), `shape_settled` (the shape once a slider is let go, and each slider of the Shape step that moved: its label as the player reads it, such as "Wing angle" or "Bend 1, both sides", with its value in degrees, or that it went), `thrown` (every setting of the throw and its kept state), `landed` (distance, time, the result card's sentence), `series_started`, `series_ended`, `throw_mode`, `named` (the name in the top bar), `shelf` (save, save as a copy, to a file, rename, duplicate, delete, open a file; each with the plane's name as the player read it, a rename with the old name, a duplicate with the copy's id and name), `answered` (a dialog and the answer) |
| The program | `notice` (every sentence of the notice strip, exactly as shown, also the one of the first frame), `gpu` (out of memory, lost, refused, reconnected, gave up), `lightened`, `too_small` (the screen became too small and the message of [D111](../interface/README.md#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing) shows, with `why`: `window`, `on_its_side` or `screen`), `large_enough` (the message went), `store_failed`, `slow_frame` (the frame's cost), `panic` (message and place), `log` (a record of the `log` facade: level, target, message), `trouble` (the journal could not write a file of the session; written once, and the player is told) |

**Format.** The `session` event carries `format`: 8 since the system's file dialog (the dialog's answers in the input record, [D127](../interface/saving.md#d127-natively-a-plane-file-goes-through-the-systems-file-dialog)), 7 since the fold tools of [D112](../interface/README.md#d112-one-tool-align-makes-every-other-fold-line-from-two-alignments) and [D113](../interface/README.md#d113-the-squash-fold-is-a-move-of-the-list-and-a-tip-that-opens-at-several-folds-asks-which) (the `squash` move, and the keys 4 and 5 of "Align" and "Free"), 6 since the round "too small" (the events `too_small` and `large_enough`, [D111](../interface/README.md#d111-below-the-smallest-size-one-message-replaces-the-screens-and-changes-nothing)), 5 since the round L2 (a press names the control it began on, among the controls of the frame before it went down, and a press beside a dialog or the menu names the place beside it; format 4 named the control under the pointer as the press ended, and none beside a dialog), 4 since the review R14 (names in `shelf`, `sliders` in `shape_settled`, and no home folder in any file, [D78](#d78-no-file-of-a-session-holds-the-home-folder)), 3 since 2026-12-11 (the `thrown` event names in `release` the shape the plane left the hand in, `balanced` or `unsettled`), 2 since the review R10 (the rows, `ended`, `part`, the store's repeated reads by reference); a log without the field is format 1. The reader reads them all: every field a later format added has a default, and the replay's check leaves out of its comparison the fields a log's format did not write yet and the kinds of events a later format writes otherwise, each by the format that added or changed it (`replay::compared`).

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
| `attach_storage` | The seed of the ids of new saved planes ([D51](../interface/saving.md#d51-a-saved-plane-is-an-id-in-a-small-store)), whether the plane in work is restored, and the places of the store and of the plane files. |
| `store`, `files` | Each answer of the store and of the plane files, in the order the core asked: a text read, a write that failed, the files listed, a file picked in the browser with its text, and since format 8 what the system's file dialog answered (`asked`, `answered`, `written_without_dialog`, `listed_without_dialog`; [session-log.md](session-log.md)). A read that gives the same text as the last read of that key on tape is `read_again` with the key only: the gallery reads every saved plane each time it opens. |
| `keep_now`, `close_window`, `open_file` | The window's call before it closes or hides; its close button, which quits as "Quit" does or asks `quit-unkept`; a file dropped onto the window, with its text. |
| `log_incomplete` | The journal could not write a file of the session, and the player was told so. |

**Who writes it.** The core stays without a journal ([D4](README.md#d4-pure-core-and-thin-shell)). A `Recorder` takes the place of the core for the shell: it has one method per entry point of the core (`frame`, `picture_ready`, `set_graphics`, `attach_storage` and the rest), writes the call as a feed and calls the core. `attach_storage` wraps the platform's store and files in `TapedStore` and `TapedFiles`, which write each answer as a feed and each failure of the store as a `store_failed` event.

**What stood in the way, and what we did.**

| Source of difference | Where | Handled by |
|---|---|---|
| Wall-clock time | egui's `RawInput::time`, the window's `dt` | Both recorded per frame. The core reads no clock ([D4](README.md#d4-pure-core-and-thin-shell)). |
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

- **Never blocking a frame.** The frame only puts a value on a channel. A writer thread turns it into JSON, appends it, and writes kept states. It flushes every line at most a second (`FLUSH_EVERY`) after it got it, on `Journal::flush`, and at once after an urgent event (`Event::urgent`): a throw leaving the hand, its landing, the end of a series, a save or another shelf action, a dialog's answer, a refused fold or shape, and every kind of trouble (`store_failed`, `gpu`, `trouble`, `panic`, a `log` error, `ended`). These are what a complaint is about right before a crash. Measured with the Classic dart in the Fold step and the pointer moving in every frame, release build: a frame took 0.600 ms without the journal and 0.618 ms with the folder sink in mode "full", so the journal costs about 0.02 ms per frame, observer included.
- **A crash loses at most the last second.** Lines are appended whole and the files are only appended to, so a killed program leaves a file that reads to its last whole line; the reader (`journal::read`) skips a cut last line. Measured (`tests/journal_folder.rs`, a child process that kills itself with SIGKILL 0.5 s after a throw): the throw's line and its kept plane are in the log, and so is a press two seconds before; a press after the throw, 0.5 s before the kill, is lost. Kept states go to a temporary name and are renamed when whole (the store's `write_atomically`); a kill between a kept state and its event leaves a file no line names, and the summary lists such files. A panic writes its event and flushes before the program ends, except in two cases, where the terminal still shows the panic: the panic came from inside the journal, whose lock the panicking thread holds; or another thread holds that lock for longer than 100 ms (`PANIC_WAIT`).
- **Old sessions go.** At the start the writer removes the oldest sessions beyond `KEEP_SESSIONS` (30) and beyond `KEEP_BYTES` (512 MiB) in all, never the one that starts, and only folders whose name is a session's. At the measured 6.7 MB for ten minutes of constant pointer movement, 512 MiB hold more than twelve hours of such sessions, so the count is the usual limit. The decision is a pure function (`journal::retention`); the folder is read and changed at the edge.

- **A deleted folder is told.** Before each flush and each kept state the writer checks that the session's `events.jsonl` is still there. If the folder was deleted or moved, it writes nothing more there (no lone `planes/` comes back) and the player is told as below, with "cannot write the session's folder …: it was deleted or moved". The `trouble` event cannot reach the deleted log; the terminal and the notice strip say it.
- **A write that fails is told.** The first file of the session that cannot be written (`events.jsonl`, `input.jsonl` or a kept state) becomes a `trouble` event, and the player reads in the notice strip "The session log could not write everything (cannot write planes/0001-rest.ron: ...). It may be incomplete from now on."; the menu entry says "Session log (incomplete)", and natively the terminal says it too. A log that cannot start at all is said on the terminal and in the menu entry, "Session log (off)", whose panel names the reason. `PAPERPLANE_JOURNAL=` with an empty value counts as unset.

**In the browser.** The event log lives in a ring in memory of `BROWSER_BYTES` (1 MiB, several thousand events), oldest lines out first, and is copied to `sessionStorage` at most every two seconds (`SAVE_EVERY`), at once after an urgent event, and when the page hides; it is kept there in pieces of 16 KiB, and a copy writes only the pieces that changed ([D81](#d81-the-browser-keeps-its-event-log-in-pieces)). `sessionStorage` survives a reload of the tab and is counted apart from `localStorage`, where the saved planes are (measured on 2026-12-10 in headless Chromium, Firefox and WebKit: with `localStorage` filled to its limit of 5 MiB, `sessionStorage` still took another 5 MiB). The input record, with `?journal=full`, stays in memory up to `INPUT_BYTES` (32 MiB) and then stops with a `trouble` event: a record without its start cannot be replayed, so it is not a ring. The last 100 kept states (`KEPT_FILES`) stay in memory; when older ones went, the reader names the kept planes the event log names but the download lacks, and says why. A panic in the browser loses its event when it came from inside the journal: the tab has one thread, so a lock that is held is held by the panicking call itself. The ring keeps the tab's earlier page loads; a reload starts a new `session` event in the same ring. When the ring drops lines, it keeps the first line of this page load, the `session` event, and counts what it dropped (`journal-dropped` in `sessionStorage`, across reloads). `journal::browser::download` gives the whole session as one file of JSON Lines, in sections (events with the count of dropped lines, input, kept states), for the player to send. Only the last page load has an input record.

**The reader's tool.** `journal::read` reads a session folder or a downloaded file. It leaves out a line cut by a crash or damaged otherwise and names it, and it notes where lines are missing (by the frames around the gap), which kept planes no line names, and which named ones the session lacks. `journal::summary` turns the events into a short timeline, one block per page load, in the words the player read: folds by the row of the step list, throws by their numbers, planes by their names. `journal::replay` plays the input record into a fresh core. `replay::Check` compares the events the replay writes with the recorded ones as it goes; where the reader knows lines are missing, it lets the replay pass until it meets the next recorded line, with no more events than lines are missing (one event per line), and compares from there. `replay::pictures` replays with a GPU and writes pictures at moments the caller names. Where the replay leaves the recorded session, it says at which frame and what differs, names the later pictures `*-unreliable.png`, and stops with a failure unless `--even-if-diverged`. Presses, keys and the kept states stay in the event log for `jq`. The commands, the moments `--at` takes and the steps to find a moment are in [session-log.md](session-log.md).

**Rejected.** `localStorage` for the browser's ring: it shares its quota with the saved planes, and a full journal would make "Save" fail. IndexedDB: asynchronous, so a write started while the page hides may never finish (the same reason as in [D52](../interface/saving.md#d52-the-plane-in-work-is-kept-by-itself)). Sending reports to a server: nothing leaves the machine.

## D78: No file of a session holds the home folder

**Decision.** A session is meant to be given away, and its paths lie in the home folder, whose name is mostly the user's: the session's folder, the store's and the plane files' (in the input record's `opening` and `attach_storage`, and in a file's name). The folder writer (`journal::folder::Hide`) writes `~` in place of the home folder (`HOME`, on Windows `USERPROFILE`) in every line and every kept state, where it begins a path. A replay needs none of the paths: the store and the files answer from the record. Since format 4 (the review R14); `tests/journal_folder.rs` searches every file of a recorded session for the home folder and the user name and replays it.

**What it does not hide.** A user name outside the home folder's path, such as one the player typed as a plane's name; the GPU's name in `graphics`, which a reader needs; a folder outside the home folder that the player chose in the save dialog ([D127](../interface/saving.md#d127-natively-a-plane-file-goes-through-the-systems-file-dialog)), such as one on a USB stick, which the dialog's answer in the input record and the notice name in full. The browser's log holds no paths.

**Rejected.** Leaving the paths out of the feeds: the core takes them in those feeds (the panel of a replayed session shows the session's folder from `opening`), and with `~` a reader still sees where the files were. Hiding every occurrence of the user name: it may be a common word, and a plane named after it would change.

## D81: The browser keeps its event log in pieces

**Decision.** The browser keeps the ring of its event log in `sessionStorage` in pieces of `PIECE_BYTES` (16 KiB), one key per piece (`paperplane/journal/<number>`), and a copy writes only the pieces that changed since the copy before: after an urgent event the last piece, and now and then also the piece the event's line closed. New lines go into the last piece, or into a new one when they do not fit; when the ring is over its 1 MiB, its first piece goes whole, so a full ring holds between 1008 KiB and 1 MiB. Which pieces a copy writes and which it removes is a pure function (`journal::ring::Ring::save`); `journal/browser.rs` carries it out. A reload reads the pieces back by their numbers, and once the whole ring that a build before this one kept under the key `paperplane/journal`.

**Why.** [D65](#d65-the-journal-stays-on-the-machine-and-cleans-up-after-itself) copies the ring at once after an urgent event, so that a crash of the tab right after it keeps it. With the whole ring under one key, each such copy wrote 1 MiB. Measured in round L2 in headless Chromium (WebGPU and WebGL2, the web build, a full ring, ten saves as a copy): 21 urgent copies took 535 ms (WebGPU) and 557 ms (WebGL2) in `setItem` alone, 14 to 47 ms each, and handing the 1 MiB text from the program to JavaScript took about 8 ms more each: about 30 ms, two frames, per urgent event. A storm of urgent events, such as a `log` error in every frame, cost frames. With pieces, measured the same way: 22 copies took 0.6 ms (WebGPU) and 1.4 ms (WebGL2) in all, none more than 16 KiB or 0.3 ms.

**What is lost in the worst case.** The same as before: an urgent event is in `sessionStorage` once its copy returns; another line waits for the next copy, which comes with the next line at least 2 s (`SAVE_EVERY`) after the last copy, with the next urgent event, or when the page hides. A tab that dies before that loses those lines, before and after this change. A copy that fails, as in a full storage, is told as `trouble`, as before; the pieces it could not write are written again only when they change.

**Rejected.** At most one copy per frame: a storm that lasts many frames still copies 1 MiB in each of them, and a tab that hangs in the frame of the event loses it. A key per line: thousands of keys, and the ring would have to remove them one by one.

## Words

The player reads "session log". The texts are in `journal/text.rs`:

| Where | Text |
|---|---|
| Menu | "Session log" while a log is kept; "Session log (incomplete)" after a write failed; "Session log (off)" when it is switched off or cannot start |
| Its panel | Where the log is ("This session is written to {folder} on this computer." or "... kept in this browser tab, until the tab closes. Nothing is sent anywhere."), what it holds, how to switch it off, and "Show the folder" or "Download the session log" |
| About panel | The first sentence of the panel and "See the menu, "Session log"."; no line while the log is off |
| Notice strip, first native session | "Paperplane keeps a log of this session on this computer. The menu says where." with "More", which opens the panel; it goes after 20 s. The browser shows no notice: its log stays in the tab. |

## How the shells use it

Where to find and read a log: [session-log.md](session-log.md).

**The shells.** `lib.rs` opens the journal before the window: natively `Mode::native` from `--journal` and `PAPERPLANE_JOURNAL` (an unknown value is reported and the log is off), then `folder::open`; in the browser `Mode::browser` from `?journal=`, then `browser::open`. It installs the `log` bridge, gives the panic hook a clone of the journal (`Journal::panicked`, then the flush), and writes the mode into the `Opening`, which the reader commands and the panel use. `cli.rs` builds that `Opening` from the options (`Options::opening`), so the opening the journal writes and the core that starts cannot differ. The window (`window.rs`) holds a `Recorder` beside the `Core` and makes every call into the core through it, journals GPU faults (`gpu`: refused, out of memory, lost, gave up), calls `Journal::frame_done` after the frame is drawn (so a slow frame counts the drawing), and flushes the journal wherever it keeps the plane in work: close, hide, suspend, exit. The browser keeps the plane in work and flushes the ring when the page hides, so a reload keeps both. `web.rs` adds `sessionLog()` to the test interface.

**What only a screen knows.** A screen calls `journal::note::note(ctx, Noted)`, which puts the note in egui's memory for this frame; `Core::frame` returns the notes in `FrameOutput::noted`, and `Recorder::frame` writes them before the observer looks at the frame. So the core and the screens hold no journal ([D4](README.md#d4-pure-core-and-thin-shell)), and a screen cannot make a `ThrowNumber`: the throws of a series are derived from the throw screen's `Told::series_throws`, which tells the values really thrown (with the arm's error) and each landing.

| Noted | Where | Event |
|---|---|---|
| `LineOffered` | `fold_stage/folding/notes.rs`, once per new line (draft, kind or mirror changed), not while the pointer is down | `line_offered`: the step it follows and its row in the step list, the steps it asks for, and each move of the list "What the line does" with the reason it is grey and the engine's error |
| `MoveChosen` | the same, when the player picks another move | `move_chosen` |
| `FoldRefused` | the same, when the proposal is refused | `fold_refused`: the step and its row, the part refused, the sentence, the engine's error (such as `PassesThrough`, `NoSpine`), the pointer's place on the sheet, and the kept file `planes/NNNN-refused.ron` with the steps before it and the refused steps |
| `ShapeRefused` | `fold_stage/shaping.rs`, once per control | `shape_refused` |
| `FoldUndone`, `FoldRedone` | `fold_stage/mod.rs` | `fold_undone`, `fold_redone` |
| `Shelf` | `core/saving.rs`, after the action, so that it knows the name a save gave and the copy a duplicate made | `shelf`: save, save as a copy, to a file, rename, duplicate, delete, choose a file, open a file; with the names the player read |
| `Answered` | every dialog with buttons: `delete-plane`, `fold-discard`, the name dialogs `save-plane`, `copy-plane` and `rename-plane`, `replace-plane`, and natively `quit` and `quit-unkept`. Natively the system's file dialogs ([D127](../interface/saving.md#d127-natively-a-plane-file-goes-through-the-systems-file-dialog)): `save-file-dialog` with `confirm` once a file was chosen and `cancel`, and `open-file-dialog` with `cancel`. The file the open dialog chose, and one of the folder's list of "Open a file" (`open-file`, where no file dialog can be shown), is logged as `shelf` with `open_file`, not as an answer | `answered`: `confirm`, `cancel`, or `other` for the third button of `replace-plane`, "Save mine first". A name dialog is answered only with a name it takes: Enter on a name that is taken or empty is no answer and writes none. A second click on the window's close button while `quit-unkept` is open writes `cancel` |

How the built journal differs from its first plan is [history](../archive/journal-part-2-deviations.md).

**The checks.**

- `tests/journal_window.rs` starts the real binary in a virtual X display (`xvfb-run`, `xdotool`, `python-xlib`; skipped without them) with `--journal full` and its state and data folders in a temporary folder, closes it as a window manager does (`WM_DELETE_WINDOW`), and reads the session folder: the `session` event first, the adapter, the window's size, the opening, `close_window` and `keep_now` in the input record, and no cut line. A second run with `--journal off` writes no state folder.
- `tests/journal_events.rs`: every way of closing a dialog or the menu is in the log (its button, a click beside it as `<name>-beside`, Escape as a key), a click beside the menu is not logged as a press on the card behind it, and the session replays with every press compared.
- `web-tests/tests/session-log.spec.ts` (WebGPU, WebGL2, phone): in a tab whose ring is full, an urgent event is in `sessionStorage` at once and no write holds more than a piece ([D81](#d81-the-browser-keeps-its-event-log-in-pieces)); the ring fills, survives a reload with both page loads in one log, `sessionLog()` returns it, the download from the menu entry reads back with the program's reader (`paperplaneReadSessionLog`, the reader of `--journal-summary`), and `?journal=full` records the input.
- `fold_stage/tests/journaled.rs`: a refused outside reverse fold is journaled with the grey moves, the chosen move, the sentence, `PassesThrough` and a kept program that `paper_fold::fold` refuses again with the same error.
- `tests/journal_throw.rs`: a kept throw, given to `paper-cli` with the options of its `thrown` event, lands where the result card said (6.700 m in 1.402 s both).
- `random_play::replay_check`: every standing run of the random player (seeds 0 to 17, 40 actions) is journaled into memory, replayed into a fresh core, and compared: every event but the clock (so every throw with its values and its landing), the kept files, and the state at the end. An ignored test runs longer (`PAPERPLANE_RANDOM_SEEDS`, `PAPERPLANE_RANDOM_LENGTH`; 60 seeds of 150 actions found no difference).
