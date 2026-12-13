---
name: agent-round
description: How the main session runs parallel agents in the paperplane repo - implementation rounds, reviews and fix rounds in worktrees - from the first STATUS.md line to the merge and the clean-up. Covers build slots, the shared pool of build slots, sccache, ports, memory and disk limits of the owner's machine, what a brief must contain, how to verify a report and how to merge without leaving main half-merged. Use before spawning any agent that builds or tests in this repo, when a report arrives, and before every merge.
---

# A round of parallel agents in paperplane

The rules of parallel work are decision D16 in `docs/ROADMAP.md`: contracts first, one owner per file, each agent in its own worktree, reports are claims. This skill is the procedure around them, with the limits of the machine it runs on. The main session follows it; agents get the parts they need in their brief.

## The machine

| Limit | Value | What follows |
|---|---|---|
| Cores | 12 | One shared pool of 12 build slots for all builds (`tools/build-slots`) |
| Memory | 31 GB, and `earlyoom` kills the largest process below 10 % free | At most four agents that build at the same time; measure a heavy test before it runs in parallel |
| `/tmp` | lives in memory (tmpfs, 16 GB) | Large scratch files go under `target/`, not into the scratchpad |
| Disk | a build folder grows to 15 to 22 GB | Delete a slot's folder at its merge; check `df -h /home` before a round |

Signs of trouble: a compiler that ends with signal 15 was killed by `earlyoom` (`journalctl --since -1h | grep earlyoom`). The code is not at fault; find what holds the memory (`ps -eo rss,comm,args --sort=-rss | head`), then run the build again.

## Build slots

A build slot is one of eight fixed build folders, `target/slot-1` to `target/slot-8` in the main checkout. Each agent that runs at the same time gets its own slot, and sources it at the start of every shell command:

```sh
. tools/agent-env 3 && cargo test -p paper-fold
```

An agent whose shell may not source a file runs `tools/in-slot 3 cargo test -p paper-fold` instead; it does the same.

`tools/agent-env` sets the build folder, the two ports of the browser tests, the shared pool, sccache and private folders for the program's saved planes and session logs. Its header explains each variable. The main checkout uses `. tools/agent-env main`.

- The folder paths are fixed on purpose. sccache finds a dependency in its cache only when the build folder has the same path as before (measured: 25 s instead of 55 s for `paper-fold` with a warm cache; a different path gave hits for half of the crates only).
- Slot 8 is the main session's, for verifying merges.
- One slot serves one source tree. Cargo names a crate's build output without its source path, so two trees in one slot can test each other's code: a reviewer's run once reported "ok" for tests of the other tree. Reviewers at the same commit may share a slot only if none builds a changed copy of the sources. Delete a slot's folder before another worktree uses it.
- Before a round: `tools/build-slots --status`. If no pool is up, start `tools/build-slots` as a background task of the session.

## Before an agent starts

1. The owner's request has its row in `docs/REQUESTS.md`.
2. The workstream has its line in `STATUS.md` under `Now` (name, objective, state, next step).
3. No two running agents own the same path. Write the owned paths into the brief. Shared files (`Cargo.toml` of the workspace, `STATUS.md`, `docs/REQUESTS.md`, `CLAUDE.md` files) stay with the main session.
4. It has a slot that no running agent uses.

## The brief

The brief is the agent's only context. It contains:

- **What the program is**, in two sentences, and what the owner wants from this round, in his words where possible.
- **The task**, with the paths the agent owns and the paths it must not touch.
- **What to read first**: the doc pages, the decisions by number, earlier reports in `.claude/reports/`.
- **Acceptance as commands**: `tools/check --changed`, plus a named slow check only where the task calls for it (`browser` for a change of what the browser shows, `tests-opengl` for drawing), and what else must hold, such as "the stored pictures do not change". An agent does not run every check: that happens once per bundle at the merge.
- **The slot line** from above, and these rules:
  - One cargo command at a time.
  - Headless only: no window on the desktop (`xvfb-run` is installed). No network.
  - No waiting loop of any kind: not on `pgrep -f`, not on a log line, not `until grep … <output file>; do sleep 5; done`. Such a loop never ends when the awaited line never comes, and it outlives its agent: on 2026-12-11 28 of them were still running hours after their agents had finished. On 2026-12-12 an agent left eight more although its brief forbade them: `until ! pgrep -f "tools/check --changed"` matches the loop's own shell, whose command line holds that text, so it can never end. Write this reason into the brief; a bare rule was not enough. A long command runs in the foreground with a timeout, or in the background, and the agent goes on when the harness reports that it ended.
  - The shell is zsh: `$VAR` does not word-split, arrays start at 1, a word starting with `=` fails. Commit messages go into a file and are passed with `-F`.
  - A change to Markdown ends with `jumanji check docs README.md crates/*/README.md` and 0 problems. Link text in square brackets is written `[\[name\]](#anchor)`.
  - A design decision gets the next free number (the highest is in `docs/README.md`) and its row in the hub.
  - Commit on the agent's branch. Do not merge, do not push.
- **The report**: lead with the outcome in two sentences. Then what changed, the output of the acceptance commands, what is still weak, and what could not be checked. For a review: findings by severity (high: breaks or misleads; medium; low), each with the steps, the evidence and the probable place of the cause; defects apart from weaknesses and ideas. Reproduce before reporting.

Reviews work best when the reviewer plays a role: a tester who plays the program and looks at pictures, the owner who writes a comment, the developer who must find that moment. A reviewer changes nothing in the repository.

## Economy: turns times context is the cost

Measured on the night of 2026-12-12 with `tools/token-report` (owner, 2026-12-13, request 201): 22 agents made 2,987 turns and re-read 613 M tokens from cache against 1.8 M tokens of output. Every tool call is a turn, and a turn re-reads the whole context (205 k tokens on average). Two thirds of the agents' calls were single searches and file reads. So the cost of a round is the number of turns times the size of the context, and these rules follow:

- **A brief is a file** under `.claude/reports/<session>/briefs/`, and the agent's prompt names it. The main session does not send the text twice, and a restart costs nothing.
- **The brief gives the map.** It names the files and the functions the task touches. For a larger area it tells the agent to run `tools/code-map <folder>` once (each file with its items and line numbers) instead of searching.
- **The brief carries the calling rules:** several commands in one Bash call; a file is read once, whole if it is under 600 lines; no narration between calls; a test run with a filter while working and `tools/check --changed` once at the end.
- **Small agents with a fresh context.** One agent, one part that fits in about 150 turns. A larger task is cut into parts that hand over by a commit and a short report. Do not resume an agent with a long history for a small rest: a fresh agent with the report costs a fraction (the throw arrow's builder had 728 turns at 224 k tokens each).
- **The model follows the work.** Sonnet for a tail that is mechanical: rerun tests, regenerate pictures, format, run the check, write the report from a draft. Opus builds. Fable designs.
- **Proof of a failing test for the main claims only:** about three tests a round are seen failing on the old behaviour, named in the report.
- **Pictures are looked at as one sheet:** `tools/contact-sheet target/<round>/sheet.png <pictures>` makes one picture of many.
- **The main session counts its own turns too** (227 k tokens a turn on 2026-12-13): one call for several commands, one dashboard commit per event, no reading of what a script can check.
- After a wave, run `tools/token-report` and compare turns and re-read tokens per agent with the wave before.

## When a report arrives

1. Save it to `.claude/reports/<round>-<topic>.md` (the folder is not in git).
2. Treat it as a claim. Read the diff and look at the pictures it names. Its checks are repeated by the bundle's run of every check at the merge, not one by one. Claims that were wrong before: "the installed tool already does this" (the binary was older than the source), numbers measured while a temporary edit was in place.
3. Look for shells the agent left: `pgrep -P <pid of the claude process> -a`, and for each shell its folder (`readlink /proc/<pid>/cwd`). End by pid every loop that belongs to the finished agent's worktree. Do this at each hand-back, not only after the round.
4. Send the owner one notification for the result (topic `paperplane`).
5. Findings of a review go into one fix round per area. An agent whose own edit was refused because the file belongs to another workstream reports the finding; the main session passes it to the owner of that file.

## Merging

`main` never shows a half-finished merge, so that the owner can build and test from it at any time. Merge in the verification worktree and move `main` forward only when the checks pass.

Merge in bundles (the owner on 2026-12-11: "bundle multiple changes and only run more isolated tests when something goes wrong, so that we can keep up a fairly high change velocity"). Collect the branches that have reported, merge them one after the other in the verification worktree (one merge commit each, no check between them), and run `tools/check` once on the result. If a check fails, run that check alone on the merge commits of the bundle, halving the range, until the branch that broke it is found; take it out of the bundle or fix it, and run every check once more. Reviews follow the same rule: one review per bundle, for what a player sees and for what changes physics or saving; a refactoring that proves unchanged results (a byte-identical dump, unchanged pictures) needs none. The random player's long hunt and the Firefox run happen once per build that the owner tests, not per bundle.

```sh
# once per session
git worktree add --detach .claude/worktrees/verify main

# per bundle, inside .claude/worktrees/verify
git checkout --detach main
git merge --no-ff -F <message file> <branch>   # once per branch of the bundle
. tools/agent-env 8 && tools/check          # once; every line must say "ok"

# then, if main moved meanwhile (it only moves by dashboard commits), still in the verify worktree
git merge main                               # joins the checked merge with main; changes STATUS.md or REQUESTS.md only

# then, in the main checkout
git merge --ff-only <the new commit>
```

- An agent that must start from a merge that is not on `main` yet gets a commit to fast-forward to that already contains `main` (join first, then hand out the commit). A brief that says `git merge --ff-only <merge>` fails as soon as `main` has one more dashboard commit, and an agent may not merge by itself.
- Do not edit a file inside the merge commit unless you format it (`cargo fmt`) before the check: the check then fails on your own line.

- `tools/check` prints one line per check and exits with 1 if any failed. Read the lines, not the end of a log: a failed format check was once missed that way.
- If the merge changes stored pictures, look at each changed picture before accepting it.
- After the merge: remove the agent's worktree and branch (only when no running reviewer still reads the branch), delete its slot folder (`rm -rf target/slot-N`), move the `STATUS.md` line to `Done`, set the request's state, notify.
- `STATUS.md` and `docs/REQUESTS.md` are committed on `main` right after each edit; they never wait for a merge.

## After a round

- Look for shells that outlived their agent: `pgrep -P <pid of the claude process> -a` must show only what still runs on purpose (checks, the usage watcher). End the rest.

- `df -h /home` and `free -g`. Slot folders of finished agents are gone; `target/debug` may be deleted too when the disk is tight (it rebuilds from sccache).
- `STATUS.md` has at most 60 lines and says what is true now.
- Leftovers that no round took are in `STATUS.md` under `Next`, with file and line.
