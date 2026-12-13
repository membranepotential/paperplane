# Saving and sharing planes

How the program keeps the plane the player works on, how a player puts planes on a shelf of their own, and how a plane travels as a file. Requested by the owner on 2026-12-10 ([request 44](../REQUESTS.md#r44)): before this, a folded plane was gone when the program closed or the page reloaded.

Decisions on this page:

- [D50: A plane file is a versioned envelope around the fold program](#d50-a-plane-file-is-a-versioned-envelope-around-the-fold-program)
- [D51: A saved plane is an id in a small store](#d51-a-saved-plane-is-an-id-in-a-small-store)
- [D52: The plane in work is kept by itself](#d52-the-plane-in-work-is-kept-by-itself)
- [D87: Saving asks for a name, and quitting says what is kept](#d87-saving-asks-for-a-name-and-quitting-says-what-is-kept)
- [D127: Natively a plane file goes through the system's file dialog](#d127-natively-a-plane-file-goes-through-the-systems-file-dialog)

Related: the fold program is the only stored state of a plane ([D6](../folding/README.md#d6-the-fold-program-is-the-only-stored-state)); platform services stay at the edge ([architecture, "A later release on Steam"](../architecture/README.md#a-later-release-on-steam)); the gallery and the words of the interface ([D18](README.md#d18-one-notebook-style-interface-for-all-screens)). The code is in `crates/paper-app/src/storage/`.
Back to the [interface page](README.md) or the [docs index](../README.md).

## Terms

| Term | Meaning |
|---|---|
| **Plane in work** | The plane the program has open: in the Fold, Shape or Throw step, or behind the gallery. There is always exactly one. |
| **My planes** | The shelf of the gallery with the planes the player saved. Each has a name, a picture and a page, like a preset. |
| **Saved plane** | A plane on that shelf. |
| **Plane file** | A text file that holds one plane: its name and its fold program. The same text is what the shelf stores and what a player sends to someone. |
| **Store** | Where the program keeps the shelf and the plane in work: a folder natively, the browser's `localStorage` in the browser, memory in tests. |

## D50: A plane file is a versioned envelope around the fold program

**Decision.** A plane file is RON text with three fields: the version of the format, the plane's name, and the fold program in exactly the RON form of a preset file. Its extension is `.paperplane`. A program reads every older version and refuses a newer one with a plain sentence. New kinds of fold steps need no new version.

What a file looks like in a text editor, shortened:

```text
// A paper plane folded in Paperplane. To fly it, open this file in
// Paperplane: "Open a file" in the gallery, or drop it onto the window.
(
    format: 1,
    name: "Long glider",
    program: (
        paper: (
            size: (width: 0.21, height: 0.297),
            grammage: 80.0,
            thickness: 0.1,
        ),
        steps: [
            Crease(Through(((0.105, 0.0)), ((0.105, 0.297)))),
            Fold(
                line: EdgeOnto(...),
                direction: Valley,
                flaps: All,
            ),
        ],
        shape: (...),
        mirror: (...),
    ),
)
```

The two comment lines tell a person who opens the file by accident what it is. The text is UTF-8 and at most 1 MiB; a program at the limit of 1000 steps ([D6](../folding/README.md#d6-the-fold-program-is-the-only-stored-state)) takes about 300 kB.

**What is not in the file.**

- **No picture.** The picture follows from the program ([D6](../folding/README.md#d6-the-fold-program-is-the-only-stored-state)). The gallery renders it, so a file cannot show a picture that differs from its plane.
- **No time.** The core has no clock ([D4](../architecture/README.md#d4-pure-core-and-thin-shell)), and the time a file was saved says nothing about the plane. The shelf is ordered by name (see [D51](#d51-a-saved-plane-is-an-id-in-a-small-store)).
- **No id.** The id belongs to the store, not to the plane ([D51](#d51-a-saved-plane-is-an-id-in-a-small-store)). A file opened twice gives two saved planes.

**Reading a file**, in this order:

1. A text larger than 1 MiB is refused: it is no plane.
2. The reader reads the field `format` alone and skips the rest.
   - A number above the version this program writes: refused, "saved by a newer Paperplane".
   - The version this program writes: the whole file is read. A word in the program that names a kind of step, line or flap choice this program does not know is refused with that word: "uses a fold this Paperplane does not know (“Tuck”)". Numbers out of range are refused with the reason `paper-fold` gives (`ProgramError`). Anything else is "not a Paperplane plane".
   - An older version: the reader of that version converts it to the current form. Version 1 is the first, so no converter exists yet.
3. A text without a `format` field is read as a bare fold program, as in a preset file or a file for `--program`: format version 0. Its name is the file name without its extension. So every fold program written before this decision opens as a plane.

**When the version goes up.** Only when an older program would read a newer file as a different plane: a field that changes the meaning of the program, or a new field that must not be ignored. A field an older program may ignore, such as a note, is added without a new version; the reader skips fields it does not know.

**New kinds of fold steps** (tucks and reverse folds were added to `paper-fold` on 2026-12-10) are new variants of `paper_fold::Step` and appear in the file under their own name. The envelope does not change, and an older program refuses such a file with the name of the step kind. For this to hold, `paper-fold` adds a step kind as a new variant, never as a new field of an existing one: an older program would skip the field and fold a different plane.

**Why RON and the program's own form.** The presets are RON already, the form round-trips exactly ([D6](../folding/README.md#d6-the-fold-program-is-the-only-stored-state), "A program read back from its file is the same program"), and a person can read and change it. A second form would be a second source of truth.

**Rejected.** JSON (a second form of the program next to the presets). A binary format (no person can read or repair it). The extension `.ron` alone: a file manager could not tell a plane from any other RON file, and a later release can register `.paperplane` with the system. A picture inside the file (it could differ from the plane).

## D51: A saved plane is an id in a small store

**Decision.** A saved plane is known by an id that the shelf gives it once and never changes; the name is only what the player reads. Whether the plane in work has unsaved changes is derived by comparing its program with the program stored under its id. The store is a small interface with one implementation per platform.

**Identity.** An id is a random 64-bit number, written as 16 hexadecimal digits, such as `3f09c2a1e0b4d771`. A plane gets one when it first goes onto the shelf: with "Save", "Save as a copy", "Duplicate" or "Open a file". The random numbers come from a generator that the shell seeds from the system's random numbers ([D4](../architecture/README.md#d4-pure-core-and-thin-shell): no randomness without a seed; tests seed it themselves). A new id is never one that is stored, nor one the program has seen since it started, such as the id of a deleted plane that is still the plane in work. Two planes with the same name are two planes.

**Names.** A name is one line of at most 60 characters that shows something. Every name enters the program in one place, `PlaneName::new`: typed in the rename dialog, read from a plane file, or read from the record of the plane in work. The rule:

- Invisible format characters are dropped: those of Unicode's category Cf (format) that show nothing or turn the writing direction. Among them are the marks, embeddings, overrides and isolates of the writing direction (U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069), which would make a name and its file name read backwards; the zero-width space U+200B; the word joiner U+2060; the byte order mark U+FEFF; and the soft hyphen U+00AD.
- Kept are the format characters a script or an emoji needs: the zero-width non-joiner and joiner (U+200C, U+200D) of Persian, Indic scripts and emoji sequences such as 👩‍💻; the tag characters of flags such as England's (U+E0020 to U+E007F); and those that show or lay out a script, such as the Arabic number signs and the format controls of Egyptian hieroglyphs. Letters of every script and emoji stay as typed.
- Control characters and line breaks become spaces, and a run of white space one space.
- A name with nothing left to show, such as one of only joiners, tags and variation selectors, counts as empty. The rename dialog then says "Give the plane a name."; a plane file's plane takes the file's name.

A file name is the plane's name with each character some system forbids replaced by "-". A name that Windows takes for a device (CON, PRN, AUX, NUL, COM0 to COM9, LPT0 to LPT9, and COM¹ to COM³, LPT¹ to LPT³, also with an extension of their own) gets "Plane " before it.

**Unsaved changes.** The program knows which saved plane the plane in work is, if any. That plane has unsaved changes when its program differs from the program on the shelf under its id, or when the shelf no longer has that id. When the shelf could not be read at the start, the program reads the restored saved plane from the store alone, so that it does not show as changed. A plane from the gallery has changes when its program differs from the preset's (`Source::changed`). No flag is stored that could go stale: undoing every change since the last save, or moving a slider back to where it was, clears "changed".

**What "Save" does.**

| The plane in work | "Save" | "Save as a copy" |
|---|---|---|
| A saved plane | Replaces the stored program under the same id; the name stays as the store has it. Offered while the plane has unsaved changes. A stored plane that this program cannot read, such as one a newer version saved meanwhile, is not replaced; the player is told to save a copy. | A new saved plane, "Long glider (copy)", which becomes the plane in work. The original stays as it was stored. |
| A preset from the gallery | Not offered: a preset is never overwritten. | A new saved plane named after the preset, "Classic dart (copy)". |
| A blank sheet, or a file opened with `--program` | Asks for the name in a dialog ([D87](#d87-saving-asks-for-a-name-and-quitting-says-what-is-kept)); the name filled in is "My plane" (then "My plane 2" and so on), or the file's name. It becomes a new saved plane. | Not offered: "Save" does the same. |

So a preset can never be overwritten, and saving a saved plane twice leaves one plane on the shelf. A copy of a copy counts on: a copy of "Long glider (copy)" is "Long glider (copy 2)", not "Long glider (copy) (copy)".

**Where the player saves.** The menu in the top bar offers the three entries on the Fold, Shape and Throw steps; the gallery's menu has none, since the plane in work is not on screen there. "Save" without unsaved changes shows and is off. Ctrl+S (Cmd+S on a Mac) does what "Save" does, also for a preset, where it saves a copy; it does nothing behind a dialog or the menu. The top bar names the plane in work; a name too long for its place ends in "…", and in a wide window narrower than about 930 points the steps move to the left, up to the title, to give the name room.

**What the player reads.** Every outcome is one sentence in the notice strip under the top bar ("Words"). A sentence that says something went well fades after 5 seconds; one that says what failed stays until the player dismisses it. A new sentence replaces the one shown.

**The shelf** lists the saved planes by name, A to Z, then by id. The card of the plane in work is marked, as the card of a preset is. A plane can be opened, renamed, duplicated, written to a file and deleted; deleting asks first. Opening a saved plane replaces the plane in work as choosing a preset does: the program asks first if the plane in work has unsaved changes. The shelf is a group of the gallery's grid after the blank sheet; a saved plane's page is a preset's page without the notes on the design.

Deleting the saved plane that is the plane in work leaves that plane open, now with unsaved changes; "Save" puts it back under its id and its last name.

A plane file that opens goes onto the shelf first, and then opens as a saved plane does, after the question if the plane in work has unsaved changes. A file dropped onto the window while a step is open brings the gallery with that question. So no file and no change is lost on the way.

**The store.** The core sees only this interface (`storage::Store`):

| Operation | Does |
|---|---|
| `read(key)` | The text under a key, or none. |
| `write(key, text)` | Stores the text under a key, whole or not at all. |
| `remove(key)` | Removes a key; a missing key is no error. |
| `planes()` | The ids of the saved planes. |

A key is one of three: the plane in work, the record set aside ([D52](#d52-the-plane-in-work-is-kept-by-itself)), or a saved plane's id. Every operation returns a `StoreError` as a value: `Full` (no room), `Forbidden` (not allowed to store), `Unavailable` (no storage at all) or `Failed` (anything else, with the system's message for the log). `storage::Library` builds the shelf on top: it reads every saved plane, keeps the list, and offers save, replace, rename, duplicate, delete, open a file and write a file.

| Where | Implementation | Keys |
|---|---|---|
| Linux | A folder: `$XDG_DATA_HOME/paperplane` if that variable holds an absolute path, otherwise `~/.local/share/paperplane` ([XDG base directory specification](https://specifications.freedesktop.org/basedir-spec/latest/)) | `work.ron`, `set-aside.ron`, `planes/<id>.paperplane` |
| Windows | `%APPDATA%\Paperplane` (the roaming application data folder) | as above |
| macOS | `~/Library/Application Support/Paperplane` | as above |
| Browser | `localStorage` | `paperplane/work`, `paperplane/set-aside`, `paperplane/plane/<id>` |
| Tests, headless runner, random player | Memory | |

No crate in the dependency tree gives the platform folders (checked in `Cargo.lock` on 2026-12-10: no `dirs`, `directories` or `etcetera`), and the rules above are a few lines, so the program follows them itself.

**Writes are atomic natively.** The store writes the text to a temporary file of this write alone, in the same folder (`.<name>.<process id>-<n>.tmp`), flushes it to the disk, and renames it over the old file. A crash before the rename leaves the old file whole and a temporary file. A later write of the same file removes such a file once it is older than 10 minutes, so that a write another window is still making keeps its own. Nothing reads temporary files.

**Why `localStorage` in the browser.** A plane is a few kilobytes, and `localStorage` holds about 5 MiB per site, room for hundreds of planes. It answers at once, as the frame loop and the store interface expect, and a write in the handler of a hiding page completes. IndexedDB holds more but answers later: the interface would have to wait, and a write started while the page hides may never finish. Its errors map plainly: a full storage throws `QuotaExceededError` (`Full`), a browser that blocks storage for the site throws `SecurityError` (`Forbidden`). A private window offers storage that the browser deletes when the window closes; the program cannot tell, and the shelf is gone with the window.

**Files to share.**

- In the browser, "Save to a file" downloads `<name>.paperplane`, and "Open a file" opens the browser's file picker for `.paperplane` and `.ron` files.
- Natively, "Save to a file" opens the system's save dialog and "Open a file" its open dialog ([D127](#d127-natively-a-plane-file-goes-through-the-systems-file-dialog)). A file dropped onto the window opens too. Only a regular file is read, and only up to one byte past 1 MiB, so a file that grows or whose size the system does not know cannot keep the window reading; a folder, a named pipe or a device is refused at once as no plane.
- Natively, where no file dialog can be shown, the program uses the **folder of plane files**: the folder `Paperplane` in the player's documents folder (Linux: `XDG_DOCUMENTS_DIR` from `~/.config/user-dirs.dirs`, otherwise `~/Documents`; Windows `%USERPROFILE%\Documents`; macOS `~/Documents`). "Save to a file" writes `<name>.paperplane` there, adding " 2" and so on to a name that is taken, says that no dialog opened, and offers "Show the folder". "Open a file" lists the plane files in that folder.
- An opened file becomes a new saved plane and the plane in work.

**Rejected.** The name as identity (a rename would make a new plane, and two planes could not share a name). A "changed" flag set by every edit (it goes stale on undo, and the fold screen would need to set it). One file holding the whole shelf (a crash during a write could lose every plane).

## D52: The plane in work is kept by itself

**Decision.** The program writes the plane in work to the store by itself, a short time after every change and before it closes, and opens with it at the next start. No "Save" is needed for that.

**The record** (`storage::Work`, the key "the plane in work") is RON with its own `format` field. It holds:

- how the plane started: a preset (by its id), the blank sheet, a saved plane (by its id, and its name as last seen on the shelf, which it keeps once the shelf no longer has it) or a file (by its name), so that the top bar names it as before and "changed" means the same;
- the fold program;
- the screen that was open: the gallery, Fold, Shape or Throw;
- the fold step the Fold step showed: all of them, or the first n.

**When it is written.**

- After a frame in which the record differs from the one written last, but at most once every 2 seconds (`storage::keeping::INTERVAL`). A dragged slider changes the plane in every frame; it is written every 2 seconds while it moves, and once more after it stops. A crash loses at most the last 2 seconds.
- At once, if it differs, when the window closes, and when the page hides or is left (`visibilitychange` to hidden, `pagehide`), which is the last moment a browser on a phone promises.
- Never in the headless runner or the random player: they have the memory store, so their runs write nothing into the player's folder.
- Never when the program was started with `--plane`, `--program` or `--step`: such a start is for a look or a test, and must not replace the plane the player keeps.

The comparison is of two plain values. It costs about as much as comparing two programs of a few dozen steps, a few microseconds; the 2 seconds bound the writes, not the comparisons.

**At the start.** Without `--plane`, `--program` and `--step`, the program opens the plane in work as it was kept, on the screen that was open. The Throw step opens only for a plane that flies; otherwise the Shape step does. A plane whose steps no longer fold opens anyway and says which step fails, as any plane does. A preset whose id no longer exists counts as the blank sheet; its program is kept.

A record that cannot be read (it was written by a newer program, or is damaged) is not overwritten: it is moved to the key "set aside" first, the program opens the gallery, and the player reads why. Natively the store copies the file's bytes, so that a record that is not UTF-8 is set aside as it was, not as the text it reads as. The record set aside stays until the next record that cannot be read takes its place. What the player reads depends on the record: one of a newer program is kept so that a newer Paperplane can still open it; a damaged one (cut short, empty, not text) is only said to be damaged and where it was set aside, natively `set-aside.ron` in the data folder. Nothing promises that any program opens a damaged record.

A record the store cannot hand out, or one that cannot be set aside (a store too full for the copy), stays where it is. The program opens the gallery, says that it could not read the plane the player was working on, and keeps nothing by itself until the next start. Keeping starts only after the record was read or set aside: `App::open_store` reads the record, restores it, and turns keeping on in one step, and nothing else turns it on.

**When the store refuses.** A failed write changes nothing in the program and loses nothing that was stored before. A failed write of the plane in work is tried again every 2 seconds until one succeeds, without waiting for the player's next input; the notice strip under the top bar says once what failed and what to do, not once per try. A failed "Save" says what failed too, and the plane stays as it was, with its changes. Each sentence names what was tried (`storage::text::Tried`): reading a file, listing the folder of plane files, showing that folder, reading the shelf, writing a saved plane, writing a plane file, or keeping the plane in work. Only a write the player asked for says "could not save".

**Two programs on one store.** All tabs of one browser share one store, and so do two native windows of the program. Then the program promises:

- Every write is whole: a saved plane and the record are always the text of one program, never a mix. Natively each write has a temporary file of its own; `localStorage` writes a key at once.
- A program reads the shelf when its gallery opens, so a plane the other one saved shows there. Until then the shelf it shows can be older than the store.
- What changes or hands out a saved plane reads it from the store first, not from the shelf shown: "Save" keeps the name the store has for the plane, "Rename" keeps the program stored, "Duplicate" copies the stored program, "Save to a file" writes the stored plane. So none of them undoes what the other program stored before, and a file holds what is stored.
- "Rename", "Duplicate" and "Save to a file" of a plane the other program deleted, or of one this program cannot read, change nothing, and the player reads which of the two it was (`storage::FetchError`).
- When both save the same plane, the last "Save" wins, as in one program. A plane one program deleted comes back when the other saves it, under its last name.
- A new plane never takes an id that is stored, nor one this program has seen, such as the plane in work after it was deleted. Ids come from the system's random numbers (`crypto.getRandomValues` in the browser), so two programs draw different ones.
- "Save" never writes over a plane this program cannot read, such as one a newer program saved meanwhile. The player reads that and is told to choose "Save as a copy".
- The record of the plane in work is the one written last; the next start opens that plane.

It does not promise:

- The plane in work of both programs. There is one record, so the next start opens the plane of the program that wrote last; the other's plane lasts only if it was saved.
- Two changes of one plane in the same instant. A change reads the stored plane, then writes it; a write of the other program between the two, microseconds apart, is lost. The stores have no locks, and `localStorage` offers none.
- A fresh view: "changed" in the top bar and the shelf shown are as of the last read.

`storage/suite.rs` checks these promises on every store with two programs on one store: save, rename, duplicate, delete and keep, interleaved.

**Rejected.** Writing in every frame (a dragged slider would write 60 times a second). Writing only on close (a crash or a phone that kills a hidden tab would lose everything). A record per tab (a reload of the page would not know its tab; `sessionStorage` would, but a second tab opened from the first copies it).

## D87: Saving asks for a name, and quitting says what is kept

**Decision.** (Added 2026-12-11, requests [91](../REQUESTS.md#r91) to [93](../REQUESTS.md#r93).) A plane gets its name from the player, in one dialog that serves three cases, and the program says what happens to unsaved changes before it quits.

- **The name dialog** asks for a name when a plane goes into My planes as a new plane: the first "Save" of a plane, and every "Save as a copy". A name is filled in and selected, so typing replaces it and Enter takes it: "My plane" for a plane of the player's own, "Classic dart (copy)" for a preset or a saved plane, the next free number if that name is taken. Enter or the button saves; Escape, "Cancel" or a click beside the dialog changes nothing.
- **A later "Save"** of a plane on the shelf replaces it under its name and asks nothing.
- **A name that cannot be taken** keeps the dialog open and says why, under the field: an empty name "Give the plane a name.", a name another saved plane has "A plane in My planes has this name. Choose another one." The button is off while the name cannot be taken, and Enter on such a name, also on one that a key typed in the same frame made, is no answer: the dialog stays as it is, the name not selected again, and the log writes no answer. Names are compared as the shelf compares them (`Library::check_name`, the only check). A plane may keep its own name when it is renamed.
- **Rename** is the same dialog, filled with the plane's name. It is offered on a saved plane's page and in the menu of the Fold, Shape and Throw steps while the plane in work is a saved plane. Both go through one code path (`core/asking.rs`).
- **Nothing moves under the pointer.** The dialog has one size for every state: the line of the message is there, empty, before any message shows, and is as high as the tallest message.
- **"Quit Paperplane"** is the last entry of the menu on every screen, and a button beside "Open a file" on the start screen, the gallery; only the native program has it, since a page in the browser cannot close itself. Without unsaved changes it quits at once. With them it asks first and says what is kept: while Paperplane keeps the plane in work ([D52](#d52-the-plane-in-work-is-kept-by-itself)), "Your changes to “My plane” are not saved in My planes. Paperplane keeps them and opens the plane again at the next start; to put them in My planes, choose Save first."; where it does not, such as after a start with `--plane`, "… If you quit now, they are lost; to keep them, choose Save first." The answers are "Quit" and "Cancel". "Quit" keeps the plane in work first and quits only once it is kept. Where the store refuses the write, a second question says why and that the changes are lost, with "Quit anyway" and "Cancel"; only "Quit anyway" quits. An Enter held down answers one question, not the next.
- **Closing the window is quitting.** The window's close button goes the way "Quit" goes once its question is answered (`Core::close_window`): it keeps the plane in work first, and closes the window without a question once it is kept, since the plane opens again at the next start. Where the store refuses the write, it asks the same second question as "Quit"; a second click on the close button while that question is open counts as "Cancel", never as "Quit anyway". Unsaved changes that are kept ask nothing on a close: the player who closes the window means to leave, and loses nothing.
- **One question at a time.** The name dialog, the question before another plane replaces the plane in work, the question before quitting and the list of the folder of plane files that "Open a file" shows where no file dialog can be shown share one place in the program (`Shell::asking` in `core.rs`), so two cannot be open together. A plane file dropped onto the window or picked while a question, the menu, the About panel or the log panel is open does not open: the notice says so, and the question stays, about the plane it asked about. The menu and the panels count because egui lets a press reach what lies behind a new dialog in its first two frames: a question opened over the menu would leave the menu's entries pressable for that long.

**Why.** Every saved plane was called "My plane", "My plane (2)" and so on, and the owner wanted to name his versions (requests [92](../REQUESTS.md#r92), [94](../REQUESTS.md#r94)). A name asked once at the first save costs one Enter for a player who does not care, and gives a player who does a name before the plane is on the shelf. A silent "(2)" for a name that is taken made two planes the player cannot tell apart; a message lets the player choose. Rename was only on the page in the gallery, away from the plane the player works on ([request 93](../REQUESTS.md#r93)). A program without its own way to quit made the player look for the window's close button ([request 91](../REQUESTS.md#r91)), and a close that says nothing leaves the player unsure whether the work is gone.

**Rejected.**

- A name field in the menu or the top bar: no room on a phone, and a name typed by accident would rename the plane.
- Asking the name on every "Save": the second save has a name already; asking again only slows the player down.
- Taking a taken name with a number added, as before: two names that differ by "(2)" say nothing about the planes.
- Two dialogs, one for saving and one for renaming: the checks, the keys and the layout would drift apart.
- Quitting without a question when the plane in work is kept anyway: true natively, but the player does not know it, and "not saved" in the top bar says the opposite. The question costs one key and says where the work is.

## D127: Natively a plane file goes through the system's file dialog

**Decision.** (Added 2026-12-12, [request 176](../REQUESTS.md#r176).) In the native program "Save to a file" opens the system's save dialog, and "Open a file" opens the system's open dialog. The program asks through the crate `rfd` 0.18 ("Rusty File Dialogs", MIT). The browser keeps its download and its file picker.

- **The save dialog** proposes the file name `<name>.paperplane` (the plane's name, as [D51](#d51-a-saved-plane-is-an-id-in-a-small-store) makes a file name of it) and filters for `.paperplane` files. The file is written where the player chose, whole or not at all, as the store writes (a temporary file beside it, then a rename). A name typed without the ending gets `.paperplane`, as the dialogs of Windows and macOS add it themselves and the portal and zenity do not; where a file of that name with the ending exists, the dialog asked only about the name as typed, so the name stays as typed and that file stays as it was. The notice says "Wrote “{file}” to the folder {folder}." and fades. The dialogs of the systems ask themselves before they replace a file that exists.
- **The open dialog** filters for `.paperplane` and `.ron` files, as the browser's picker does, and offers "All files" as a second filter, for a plane file under another name. The file chosen opens as a file dropped onto the window does: onto the shelf, then open, after the question if the plane in work has unsaved changes.
- **"Cancel"** in either dialog changes nothing, writes nothing and says nothing.
- **Where the dialog starts.** In the folder of plane files once it exists, else in the documents folder, every time. The program keeps no settings, so it remembers no last folder: that would need a store of settings for one value.
- **The frame loop never waits.** The program opens the dialog over its window and goes on drawing. A thread of its own waits for the answer and wakes the window; the next frame takes the answer. One dialog at a time: "Save to a file" or "Open a file" while one is open asks nothing more. The text written is the plane as it was when the player chose "Save to a file".
- **Where no dialog can be shown**, the program says so and uses the folder of plane files, as before this decision (memory files, and session logs of format 7, use that folder as the usual way and show the sentences they showed then) ([Files to share](#d51-a-saved-plane-is-an-id-in-a-small-store)): "Save to a file" writes there and says "Paperplane could not open a file dialog here, so it wrote “{file}” to the folder {folder}.", with "Show the folder", until the player dismisses it; "Open a file" lists the folder under "Paperplane could not open a file dialog here."
- **The session log** records each answer of a dialog in the input record, and a replay plays that answer without a dialog and without a file ([D64](../architecture/logging.md#d64-the-input-record-holds-every-call-into-the-core)). The event log writes the save dialog's answer as `answered` of `save-file-dialog` (`confirm` or `cancel`), a cancelled open dialog as `answered` of `open-file-dialog` with `cancel`, and a file the open dialog chose as `shelf` with `open_file`, as the folder's list does.

**On Linux** `rfd` asks the desktop portal (`xdg-desktop-portal`, the interface `org.freedesktop.portal.FileChooser`) over D-Bus. The portal shows the dialog of the desktop: GTK's, GNOME's or KDE's. `rfd` loads `libdbus-1` when it asks, and runs `zenity` where the portal fails (rfd's documentation on docs.rs and its source, version 0.18.0 of 2026-11-07, read on 2026-12-12). The build has only the portal backend (features `xdg-portal` and `wayland`): no GTK is linked, and no async runtime is pulled in. `rfd` added two crates to `Cargo.lock`, itself and `objc2-uniform-type-identifiers` (macOS only); its other dependencies were in the build already. Windows and macOS show their own dialogs with the same code.

`rfd` answers a dialog that could not be shown as if the player had cancelled. So before it asks, the program checks whether a dialog can be shown (`storage::dialog::can_show`): on Linux and the BSDs when `zenity` is on the `PATH`, or when a session bus runs and an installed portal names `org.freedesktop.impl.portal.FileChooser` in its `.portal` file (in `xdg-desktop-portal/portals` of a folder of `XDG_DATA_DIRS`). Windows and macOS always have a dialog.

**Limits.**

- **The check passes, but no dialog appears.** Then "Save to a file" and "Open a file" do nothing visible, as a cancelled dialog does. The cases, read in rfd 0.18.0 (review R37):
  - The portal answers with response code 2, the code of a backend that failed. rfd takes it as "Cancel", tries no zenity, and logs nothing.
  - The portal cannot be asked and zenity fails too: no `libdbus-1` and no zenity, zenity cannot reach the display, or zenity returns a path that is not UTF-8. rfd logs an error then, which reaches the session log's `log` events; the program does not take it as "no dialog". That would need a second way for the dialog to learn of a failure, through the process's one logger.
- **The check fails, but a dialog would show.** Inside a Flatpak or a Steam runtime container, the host's `.portal` files are not under `XDG_DATA_DIRS`, while the portal on the session bus answers. The player then gets the folder of plane files instead of the dialog (not verified). A question to the session bus for `org.freedesktop.portal.FileChooser` would decide it reliably, and needs a D-Bus client in the program.
- macOS joins the endings of every filter into one list, so "All files" is likely no filter there (read in rfd's source, not tried).
- A panic in rfd's thread runs the program's panic hook: the log gets a `panic` event while the program runs on and takes the dialog as cancelled. rfd's unwraps are on constants.
- Where the program quits while a zenity dialog is open, that dialog stays on screen: rfd does not end its process.
- Without a documents folder (`HOME` unset), the dialog starts in an empty start folder, which each system reads its own way.
- The headless runner and the random player have memory files, which go through a folder of plane files: they never take the path through a dialog. The tests take it with a scripted dialog.
- The dialogs of Windows and macOS have not been tried; the build for them is not checked here.
- On Wayland the portal places the dialog over the window through `rfd`'s feature `wayland`; this was not tried (the owner's desktop is i3 on X11).

**Why.** The owner asked for the system's file picker natively ([request 176](../REQUESTS.md#r176)). A fixed folder hid where a file went, and a player could not put a file where they keep their own files. The system's dialog knows the player's folders, bookmarks and recent places, and looks as the player knows it.

**Rejected.**

- A file dialog drawn by egui inside the window: it is not the system's dialog, knows none of the player's bookmarks, and would be more interface for this program to keep.
- `rfd`'s GTK backend (`gtk3`): it links GTK 3 into the program, which every Linux system would then need to start the program at all; the portal backend needs nothing at the start.
- Remembering the last folder: see above.

## Words

In the style of [D18](README.md#words): sentence case, plain verbs, a sentence that says what happened and what to do. `{name}` is the plane's name, `{file}` the file's name.

| Where | Text |
|---|---|
| Menu in the top bar | "Save", "Save as a copy", "Save to a file", "Rename" for a saved plane; natively last "Quit Paperplane" |
| First "Save" (dialog) | "Save in My planes", a field with a name filled in and selected, "Save" and "Cancel" |
| "Save as a copy" (dialog) | "Save a copy in My planes", the same field and buttons |
| Top bar, the plane's name | "{name}", and "{name}, changed" while it has unsaved changes |
| After "Save" (notice strip) | "Saved “{name}” in My planes." |
| Gallery, the shelf's heading | "My planes" |
| Gallery, an empty shelf | "Planes you save show here. Fold a plane, then choose Save in the menu." |
| Gallery, open a file | "Open a file" |
| Page of a saved plane | Under the name "One of your planes."; "Open this plane", "Fold it step by step", "Throw it", "Rename", "Duplicate", "Save to a file", "Delete" |
| Delete question | "Delete “{name}”? It cannot be brought back." with "Delete" and "Keep it" |
| Rename | "Rename the plane", a field with the name, "Rename" and "Cancel" |
| A name that cannot be taken, in any name dialog | Empty: "Give the plane a name."; taken: "A plane in My planes has this name. Choose another one." |
| Opening a plane over unsaved changes | "“{name}” has changes to {what} that are not saved. If you open “{other}” now, they are lost." with "Open", "Save mine first" and "Keep mine"; `{what}` lists "its paper", "its folds", "its shape" as changed |
| "Quit Paperplane" with unsaved changes, kept ([D52](#d52-the-plane-in-work-is-kept-by-itself)) | "Your changes to “{name}” are not saved in My planes. Paperplane keeps them and opens the plane again at the next start; to put them in My planes, choose Save first." with "Quit" and "Cancel" |
| The same, not kept | "Your changes to “{name}” are not saved. If you quit now, they are lost; to keep them, choose Save first." |
| "Quit" or the window's close button could not keep the changes | "Paperplane could not keep your changes to “{name}”: {why}. If you quit now, they are lost; to keep them, choose Cancel, then Save to a file." with "Quit anyway" and "Cancel"; `{why}` such as "the disk is full" |
| A plane file dropped or picked while a question, the menu or a panel is open | "“{file}” did not open while a question, the menu or a panel is open. Close it, then open the file again." |
| After "Duplicate" | "Added “{name} (copy)” to My planes." |
| After a file was opened | "Added “{name}” to My planes." |
| After "Save to a file", native | The system's save dialog; after it, "Wrote “{file}” to the folder {folder}.", the folder the player chose |
| Native "Open a file" | The system's open dialog |
| "Save to a file", native, no file dialog | "Paperplane could not open a file dialog here, so it wrote “{file}” to the folder {folder}." with "Show the folder"; it stays until dismissed |
| "Open a file", native, no file dialog | A dialog "Open a file": "Paperplane could not open a file dialog here. Plane files in {folder}:", the files by name, and "Cancel" |
| The same, empty folder | "Paperplane could not open a file dialog here, and {folder} holds no plane files. Put a .paperplane file there, or drop one onto the window." |
| A file that is no plane | "“{file}” is not a Paperplane plane. Choose a file that ends in .paperplane." |
| A file too large | "“{file}” is too large to be a plane. Choose a file that ends in .paperplane." |
| A file from a newer version | "“{file}” was saved by a newer Paperplane. Update Paperplane to open it." |
| A step kind this version does not know | "“{file}” uses a fold this Paperplane does not know (“{kind}”). Update Paperplane to open it." |
| Numbers out of range | "“{file}” is damaged: {reason}. Ask for the file again." |
| A plane whose steps no longer fold | The plane opens; the hint says which step fails, as for any plane ("Step 3 does not fold: …"). |
| A file Paperplane may not read | "Paperplane may not read “{file}”. Check the file's permissions, or choose another file." |
| A file that could not be read otherwise | "Paperplane could not read “{file}”. Try again, or choose another file." |
| "Open a file", a folder it may not read, native | "Paperplane may not read the folder {folder}. Check the folder's permissions, or drop a plane file onto the window." |
| "Open a file", a folder it could not list, native | "Paperplane could not list the plane files in {folder}. Try again, or drop a plane file onto the window." |
| "Open a file", the picker did not open, browser | "Paperplane could not open the browser's file picker. Reload the page, then try again." |
| "Show the folder" failed, native | "Paperplane could not open the folder {folder} in a file manager. Open the folder yourself; your file is there." |
| The shelf may not be read, native | "Paperplane may not read My planes in its folder {folder}. Check the folder's permissions." |
| The shelf may not be read, browser | "Paperplane may not read My planes: this browser does not let the page store anything, as in a private window. Open Paperplane in a normal window to keep your planes." |
| The shelf could not be read otherwise | "Paperplane could not read My planes. Restart Paperplane to try again." |
| A write the player asked for, store full, browser | "Paperplane could not save: the browser's storage for this page is full. Delete planes you no longer need from My planes." |
| A write, store full, native | "Paperplane could not save: the disk is full. Free some space, then try again." |
| A write, store forbidden, browser | "Paperplane could not save: this browser does not let the page store anything, as in a private window. Open Paperplane in a normal window to keep your planes." |
| A write, store forbidden, native | "Paperplane could not save: it may not write to its folder {folder}. Check the folder's permissions." For a file in the folder the save dialog chose, `{folder}` is that folder. |
| A write, any other failure | "Paperplane could not save. Try again; if it keeps failing, restart Paperplane." (the system's message goes to the log) |
| Keeping the plane in work, store full, browser | "Paperplane cannot keep the plane you are working on: the browser's storage for this page is full. Delete planes you no longer need from My planes; Paperplane keeps trying." |
| Keeping, store full, native | "Paperplane cannot keep the plane you are working on: the disk is full. Free some space; Paperplane keeps trying." |
| Keeping, store forbidden, browser | "Paperplane cannot keep the plane you are working on: this browser does not let the page store anything, as in a private window. Open Paperplane in a normal window to keep your planes." |
| Keeping, store forbidden, native | "Paperplane cannot keep the plane you are working on: it may not write to its folder {folder}. Check the folder's permissions; Paperplane keeps trying." |
| Keeping, any other failure | "Paperplane could not keep the plane you are working on and keeps trying. Choose Save to a file to keep it meanwhile." |
| No storage at all, whatever was tried | "Paperplane cannot keep planes here: there is no place to store them." |
| A kept plane of a newer version | "The plane you were working on could not be opened: a newer Paperplane saved it. It is kept aside, so a newer Paperplane can still open it." |
| A kept plane with a step kind this version does not know | "The plane you were working on could not be opened: it uses a fold this Paperplane does not know (“{kind}”). It is kept aside, so a newer Paperplane can still open it." |
| A kept plane that is damaged, native | "The plane you were working on could not be opened: its record is damaged. Paperplane set the record aside as set-aside.ron in the folder {folder}; choose a plane to go on." With numbers out of range: "its record is damaged: {reason}". |
| A kept plane that is damaged, browser | "The plane you were working on could not be opened: its record is damaged. Paperplane set the record aside in this page's storage; choose a plane to go on." |
| A kept plane the store cannot hand out or set aside | "Paperplane could not read the plane you were working on, so it leaves it as it was and does not keep this one by itself. Save your plane to keep it." |
| "Save" over a plane a newer version saved | "A newer Paperplane has saved this plane meanwhile, so this one does not save over it. Choose Save as a copy to keep your changes." |
| "Save" over a stored plane that is damaged | "The stored plane can no longer be read, so Paperplane does not save over it. Choose Save as a copy to keep your changes." |
| "Rename", "Duplicate" or "Save to a file" of a plane another window deleted | "“{name}” is no longer in My planes; another window deleted it." |
| The same of a plane a newer version saved | "A newer Paperplane has saved “{name}” meanwhile, so this one cannot rename it. Rename it in the newer Paperplane." For "Duplicate": "… cannot copy it. Duplicate it in the newer Paperplane."; for "Save to a file": "… cannot write it to a file. Save it to a file in the newer Paperplane." |
| The same of a stored plane that is damaged | "The stored plane “{name}” can no longer be read, so Paperplane cannot rename it; it leaves it as it is." ("copy it", "write it to a file") |

A path is shown only natively, where the player can open it; the browser never shows one. "Show the folder" is offered only natively.

## Tests

| What | Where |
|---|---|
| Every preset and random programs of the fuzz test round-trip exactly through a plane file; a bare program reads as version 0; a newer version, an unknown step kind, numbers out of range and garbage are refused with the right error; no input panics (random bytes and mutated valid files); names drop invisible format characters and keep emoji and joiners; file names avoid every device name of Windows. | `storage/format.rs` |
| Every sentence about a failure ends with a full stop, shows no system message and no path in the browser, and only a write says "could not save"; a damaged record is promised to nobody. | `storage/text.rs` |
| One suite for every store: save, list, rename, duplicate, delete, replace, the plane in work, the record set aside, errors as values, and two programs on one store, with a file of a plane the other saved and a rename, a copy and a file of a plane the other deleted. | `storage/suite.rs`; run on the memory store (unit tests), on the folder store in a temporary folder (`tests/storage.rs`), and on `localStorage` in the browser (`web-tests/tests/saving.spec.ts`). |
| The folder store: a crash between write and rename, run through the real write (`storage/folder.rs`); a folder without write permission; two threads writing one key at once; a plane file that cannot be read among good ones; a name of wide characters written to a file; a folder, a named pipe and `/dev/zero` refused at once; a record that is not UTF-8 set aside byte for byte. | `storage/folder.rs`, `tests/storage.rs` |
| When the plane in work is written, and that a failed write is tried again. | `storage/keeping.rs` |
| Save, save as a copy, a preset never overwritten, export and import into a fresh store, restore; a failed write of the plane in work tried again each interval until the store has room. | `state/shelf.rs`, `state/work.rs` |
| The shelf in the gallery: cards by name after the blank sheet, an empty shelf, a saved plane's page and its actions, the page's one main action, the delete question, a page whose plane another tab deleted. | `gallery/shelf_tests.rs` |
| [D87](#d87-saving-asks-for-a-name-and-quitting-says-what-is-kept): the one check of a typed name (`Library::check_name`). Headless: the first save asks for a name and later saves do not, Escape and Enter; a taken and an empty name refused in place; rename from the menu; "Save mine first"; quit with unsaved changes, kept and not kept, and at once without them; the window's close button, kept, not kept, and closed twice. [D86](README.md#d86-a-planes-page-has-one-main-action-and-its-step-tabs-open-the-plane-shown): a step tab on a plane's page opens the plane shown (`tests/shell.rs`). | `storage/library.rs`, `core/saving_tests.rs` |
| Through the whole program, headless: save, change and save again; a preset never overwritten and copies of copies; rename with the keyboard and an empty name; duplicate, delete, and the question before a saved plane replaces unsaved changes; plane files out and in, natively listed and picked; a full store, a store that refuses at the start; the plane in work kept and restored, and nothing kept after a start that named a plane; a record that does not read, and one that cannot be set aside; a dropped file over unsaved work, and one dropped while a question is open; "Save mine first" with a store that refuses, Cancel, a taken name and a plane saved before; "Quit" with a store that refuses the plane in work; a rename and a copy in a second program; a deleted plane in work after a restart; ids that repeat after a restart; "Save" over a plane a newer version wrote; a long name in the top bar at 320, 720 and 1280 points; failures that are no save (a file it may not read, a folder it cannot list or show, a shelf it cannot read at the start and when the gallery opens); rename, copy and file of a plane another window deleted or a newer version rewrote; a damaged record; a saved plane in work restored unchanged when the shelf cannot be listed, and a file of a plane another window saved. | `core/saving_tests.rs` |
| [D127](#d127-natively-a-plane-file-goes-through-the-systems-file-dialog): the save dialog writes the file where the player chose, proposes the plane's name and starts in the documents folder; "Cancel" writes nothing and is logged; a folder the program may not write to is named in the sentence about it; the open dialog's file opens; without a dialog the file goes into the folder of plane files and the player reads so; a replay of a session that saved through the dialog and cancelled it asks no dialog, writes no file and does what the session did; a name typed without the ending gets it, unless that file exists; without a dialog, the list of "Open a file" says so. The check whether a dialog can be shown on Linux, zenity included. A session of format 7 with a native save replays to its end. Pictures of the notice after a save through the dialog. | `core/saving_tests.rs` (module `dialog`), `storage/dialog.rs`, `tests/journal_replay.rs`, `tests/saving_screens.rs` |
| The random player plays on memory storage that a few planes fill, with a folder of files to open, and checks that the sentence about saving never shows a raw error. | `random_play/` |
| Closing and starting again on a data folder: the plane in work and the shelf come back. | `tests/storage.rs` |
| Pictures: the shelf, a saved plane's page and its rename dialog, the save and copy dialogs and a taken name, the questions before opening another plane and before quitting, the menu, the notice, a long name; desktop and a phone of 390 by 844 points. | `tests/saving_screens.rs` |
| In the browser: the store suite, a reload with the plane in work and the shelf back, a download and a picked file, a file that is no plane, a full store. | `web-tests/tests/saving.spec.ts` |
