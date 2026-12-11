# The session journal, part 2: deviations from the plan

Written 2026-12-10, with the second part of the session journal. It compares the built code with a plan that no page holds any more. The current text is in [logging.md, "How the shells use it"](../architecture/logging.md#how-the-shells-use-it). Back to the [archive](README.md).

The plan had a generic `Noted::Event(Event)`; the typed variants of `Noted` are narrower and cannot carry a derived event by mistake. The menu entry opens a panel (where, what, how to switch it off, and the button) instead of acting at once, because the player should read where the log is before a folder opens or a file downloads. The browser shows no first notice. The random player journals into memory for the replay check; it still writes no files.
