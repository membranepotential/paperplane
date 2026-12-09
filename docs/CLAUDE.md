# docs/: maintenance rules

This folder holds the design: what we build, why, and in which order. The code is the source of truth for how it is built. Do not describe file trees or function lists here that the code already shows.

## Structure

- [README.md](README.md) is the hub. It links to every page and holds the table of all decisions.
- One folder per topic, with a `README.md` as its entry page: `architecture/`, `folding/`, `flight/`, `rendering/`. A topic that grows gets more files in its folder, listed in its `README.md`.
- `ROADMAP.md` holds milestones and the rules for parallel work.
- `research/NN-topic.md` holds facts with sources.

## Rules

- **Topic page header.** Each topic page starts with a summary, the list "Decisions on this page", and links to related pages and research.
- **Decisions.** A decision is a heading `## D<n>: <short title>` on the page of its topic. The title uses plain words without punctuation, so the link anchor is predictable. A new decision gets the next free number and a row in the table in `README.md`. Numbers are never reused.
- **Changing a decision.** Edit it in place, add the date and the reason, and do it in the same commit as the code change.
- **Links.** Link to the heading you mean, not only to the page. After editing, check that every internal link and anchor resolves.
- **Research.** State the source for every fact. Mark a fact as **unverified** if it comes from one source only or from memory. Topic pages cite the research notes and do not repeat them.
- **Status.** What is running, done or next belongs in `STATUS.md`, not here. Pages here do not say "currently" or "soon".
- **Language.** Plain words, short sentences, active voice. Define a term on first use and keep it. Tables for comparisons and lists, paragraphs for reasoning.
