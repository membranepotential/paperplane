# docs/: maintenance rules

This folder holds the design: what we build, why, and in which order. The code is the source of truth for how it is built. Do not describe file trees or function lists here that the code already shows.

## Structure

- [README.md](README.md) is the hub. It links to every page and holds the table of all decisions.
- One folder per topic, with a `README.md` as its entry page: `architecture/`, `folding/`, `flight/`, `rendering/`, `interface/`, `aesthetics/`. A topic that grows gets more files in its folder, listed in its `README.md`.
- `ROADMAP.md` holds milestones and the rules for parallel work.
- `research/NN-topic.md` holds facts with sources.
- `REQUESTS.md` is the ledger of the owner's requests, ideas, decisions and working rules, each with its state and its step. `WEAKNESSES.md` holds every known weakness with its rank (importance 1 to 3, feasibility A to C); a round that fixes one removes its row, and whoever finds one adds a row. `TRY-IT.md` tells a tester how to start the program and what to try.
- `archive/` holds history: plans, designs and evaluations that no longer describe the program. Its `README.md` lists them.

## Rules

- **Topic page header.** Each topic page starts with a summary, the list "Decisions on this page", and links to related pages and research.
- **Decisions.** A decision is a heading `## D<n>: <short title>` on the page of its topic. The title uses plain words without punctuation, so the link anchor is predictable. A new decision gets the next free number and a row in the table in `README.md`. Numbers are never reused.
- **Changing a decision.** Edit it in place, add the date and the reason, and do it in the same commit as the code change.
- **Links.** Link to the heading you mean, not only to the page. After editing, check that every internal link and anchor resolves.
- **References are links to rows.** Write a decision as `D23`, a request as `request 173`, a weakness as `weakness 13`, a step of the order as `step B3`, then run `tools/link-ids`: it links each to its row and gives new rows of `REQUESTS.md`, `WEAKNESSES.md` and the order their anchors. Do not write `R173` for a request (reviews are named so). A round is never named D with a number, and a step of the order never starts with D.
- **`REQUESTS.md` is a ledger with rules for what gets a row** (owner, 2026-12-13, request 200); they are at its top. In short: a row for what the owner wants built or changed, an idea, a decision or a working rule; no row for a question the chat answers, a word about one session, or a correction of what Claude just did; a follow-up extends its row.
- **Research.** State the source for every fact. Mark a fact as **unverified** if it comes from one source only or from memory. Topic pages cite the research notes and do not repeat them.
- **Pages describe the program as it is on `main`.** A change to the program changes its pages in the same commit, the summary lines of the hub and of the topic page included. Before you finish a change, search `docs/` and the crate's `README.md` for the names and numbers you changed.
- **`TRY-IT.md` is a guide, not a log** (owner, 2026-12-12, request 179). It gives an overview of what the program can do and explains each feature: what it is, how to use it (presses and keys), what to look for. It is ordered by screen and feature, never by bundle or date. A change to a feature rewrites that feature's part in place. What is new since the owner's last test is one short list at the top, replaced with each build for him, each entry a link into the guide.
- **A design that is not built** says so in its first lines: the date, that it is not built, and which step of `ROADMAP.md` builds it. When a part of it is built, move that part's text into the page that describes the program, in the same commit, and leave one line with a link in the design. When all of it is built or given up, move the design page to `archive/`.
- **A decision that no longer holds** keeps its number and its heading, with one line under it: the date and the decision that replaced it. Move its long text to `archive/` if it would mislead a reader.
- **History goes to `archive/`:** finished plans, designs that were built, evaluations that a later measurement replaced, accounts of how something was found. An archived page starts with a line that says when it was written and where the current text is, and gets a row in `archive/README.md`. A page outside the archive links into it only as history.
- **Research pages are dated notes on sources.** A sentence in one that says what our program does carries its date; correct it in place when the program changes.
- **Status.** What is running, done or next belongs in `STATUS.md`, not here. Pages here do not say "currently" or "soon".
- **Language.** Plain words, short sentences, active voice. Define a term on first use and keep it. Tables for comparisons and lists, paragraphs for reasoning.
