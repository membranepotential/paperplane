---
name: cloud-box
description: The rented CPU machine of the paperplane repo - an AWS spot instance with 64 vCPUs that works as remote build slots through tools/cloud-box, with job output saved to S3. Covers who may start and stop it (the main session only), how an agent runs a build, test, Julia simulation or the browser tests' software project there (`tools/cloud-box run --slot N -- COMMAND`), checkpoints for long jobs, what to do on exit 75 and 76, getting results back after the box is gone (`fetch`), the lease, the idle guard, the budget and the cost ledger. Use before starting or stopping the box, before sending work to it, when an ntfy alert about it arrives, when a session starts while the box may still be up, and whenever someone asks what the box costs.
---

# The cloud box: remote build slots on a rented machine

`tools/cloud-box` rents one AWS spot instance with 64 vCPUs, at least 128 GB memory and a 250 GB disk, in Ireland (`eu-west-1`), Stockholm (`eu-north-1`) or Paris (`eu-west-3`). It costs about 0.35 to 1.00 USD an hour while it runs, and nothing after it is gone. The tool's own help (`tools/cloud-box --help`, the comment at its top) is the reference for every command; this skill gives the rules.

It is for work that needs processors: clippy, the tests of `paper-geom`, `paper-fold`, `paper-flight` and `paper-cli`, flight sweeps, fuzz runs, the flow simulation in Julia, the browser tests' `chromium-software` project. It has no graphics card: `paper-app` and `paper-render` tests that compare stored pictures, and the GPU browser profiles, stay local. **The last full `tools/check` before a merge runs locally;** a result from the box is advisory, because a different machine can flip a sensitive flight test.

## The rules

1. **Only the main session starts, extends and stops the box** (`up`, `extend`, `provision`, `down`). An agent never does, and `run` never starts it.
2. **The box is on only while work is queued for it.** Start it when a batch of work is ready; `down` it when the batch is done or the next use is more than an hour away. Before the session ends, run `tools/cloud-box down` and see "nothing of the box is left in AWS".
3. **The budget** (the owner, 2026-12-11: "its your budget"): 10 euros a month is the target, 20 the limit. `up` and `extend` refuse a lease that would cross the limit. There is no limit on the number of starts.
4. **AWS can take a spot box back at any moment** (two minutes' notice). So:
   - **A job longer than ten minutes writes checkpoints into a `--pull` path and can continue from them.** Drive it as chunks; a lost box then costs one chunk.
   - **After exit 75 an agent does not retry on the box in a loop.** It runs the work locally (`tools/in-slot N COMMAND`) or reports. Only the main session decides about a new box.

## For an agent: running work on the box

The main session says in the brief which slot (1 to 8) the agent uses; one slot per worktree. Then, from anywhere in the agent's worktree:

```sh
tools/cloud-box run --slot 3 -- cargo test -p paper-flight
tools/cloud-box run --slot 3 -- cargo clippy --workspace --all-targets -- -D warnings
tools/cloud-box run --slot 3 --pull tools/flow-sim/out -- julia --project=tools/flow-sim tools/flow-sim/run.jl
tools/cloud-box run --slot 3 -- bash -c 'trunk build --release && cd web-tests && pnpm install --frozen-lockfile && pnpm exec playwright test --project chromium-software'
```

`run` copies the worktree's files to `/work/slot-N` on the box, uncommitted ones included, by content (a changed file gets the time of the copy, so cargo rebuilds it). It never copies `library/` (copyrighted material), `target/`, `.claude/`, `dist/` or `node_modules`. Nor `.git`: a command that asks git, such as `tools/check --changed`, fails there (`not a git repository`); run that one locally, or send the single checks (`cargo clippy …`, `cargo test -p …`) to the box. The command runs in the same relative folder, with the slot's own build folder, sccache, and the same `APP_PORT` and `PROBE_PORT` as the local slot. The output streams back, and `run` exits with the command's exit code.

`--pull PATH` (relative to the worktree, repeatable) names the job's results. They are saved to S3 every 5 minutes while the job runs, at its end, when AWS announces it takes the box back, and when the box shuts down; at the end `run` copies them back into the worktree. After a lost box, `tools/cloud-box fetch JOB` gets the last saved state into the worktree, also when no box is up, and `tools/cloud-box log JOB` reads the saved log.

| Exit | Meaning | What to do |
|---|---|---|
| the command's | the command ran | read its output as usual |
| 75 | no box is up, it is still being provisioned, it does not answer, or it was taken back (the line says which) | run the work locally or report; never retry on the box in a loop. For a job with `--pull`: `fetch JOB` first, then continue from its checkpoint |
| 76 | another job holds this slot on the box | you used a slot that is not yours: report it |

The job runs detached on the box. If only the connection drops (the line says "the box is still up"), the job goes on: `tools/cloud-box log JOB --follow` attaches again and ends with the job's exit code; `run` prints the job's name first. For work longer than about 8 minutes, start it with `--detach` and follow it with `log JOB --follow` in a background shell. `tools/cloud-box cancel JOB` stops a job.

When a lease is about to end, `run` warns. Tell the main session; never write the box's lease file yourself.

## For the main session: the box's life

```sh
tools/cloud-box up --hours 3      # starts it, then provisioning (about 6 min) runs on the box
tools/cloud-box log provision --follow
tools/cloud-box status            # up or down, lease, cost so far, running jobs, load, disk, S3 size
tools/cloud-box extend 2          # two hours more; the hard end becomes 12 hours from now
tools/cloud-box down              # saves, terminates, verifies nothing is left in AWS
tools/cloud-box ledger            # every session with its cost, and the months
```

- **Which box:** `up` ranks the offers first by AWS's placement score of the zone (1 to 10: how likely a spot request there succeeds now), then by how often AWS takes the type back (Spot Instance Advisor classes 0 to 4, under 5 % a month to over 20 %, a 30-day average), then by price per core, and prints score and class. Zones scoring below 7 come last, with a warning. It skips a zone and type where AWS took a box back in the last 12 hours. `--type T` takes any type you name (at most 64 vCPUs per region: the account's spot quota in each of the three regions). On 2026-12-11 two boxes of class 0 and 4 were taken back within 6 and 17 minutes in Paris and Stockholm, where the score was 3 to 5, while Ireland scored 9: the score is the better guide on a given night.
- **Before `up`:** the AWS session must be valid. When a command says "the AWS session has expired", send one ntfy to the owner (topic `paperplane`) asking for `aws sso login`, and work locally meanwhile. A box that is up turns itself off without AWS access.
- **The lease:** 3 hours by default. The box powers itself off at the lease's end, mid-job or not, so extend before it ends; the watcher sends an ntfy 15 minutes before. The hard end is 12 hours after boot or after the last `extend`, so a box that someone keeps extending can run for days, and a forgotten one is gone within 12 hours.
- **Register it:** while the box is up, `STATUS.md` `Now` has one line for it (instance type, lease end, which slots belong to which agent). Remove the line at `down`.
- **Slots:** give each agent its own slot number, the same as its local slot, and one slot per worktree.
- **Taken back:** the ntfy title says "taken back by AWS". The jobs on the box are lost except what was saved; agents get exit 75 and continue locally. Start a new box if the work still needs one; `up` then avoids that zone and type.
- **New tools on the box:** add one step to `tools/cloud-box-provision.sh`, commit it, then `tools/cloud-box provision` on a running box (or the next `up` installs it). Versions beside the compiler come from `mise.toml`; Rust, sccache and Julia are pinned in the provisioning file.

## What survives the box: the S3 bucket

The box's disk is deleted with it. What survives is in the S3 bucket `paperplane-box-<account>` in Paris, which `up` creates once together with the AWS role `paperplane-box`. The box gets that role, so no key sits on the box; it may read and add objects in this bucket only, never delete them.

| Prefix | Content | Kept |
|---|---|---|
| `keep/JOB/PATH` | every `--pull` path of every job | until deleted by hand |
| `logs/JOB.log` | every job's log and exit code | 180 days |
| `sccache/` | the compiler cache | 30 days unused |

sccache's key includes the build folder's path, so slot N on a new box builds warm from what slot N built before (measured: 17 of 17 hits), and different slots do not share results.

## What switches the box off

Nobody has to remember the box, but `down` is still the plan:

1. `down` saves once more, terminates the instance and checks that no instance and no volume with the tag `paperplane-box` is left.
2. On the box, a timer runs every minute and powers the box off when the lease ends, after 30 minutes without a job and with a load below 1, and at the hard end (also a scheduled `shutdown`). The instance was launched with "shutdown terminates" and its disk with "delete on termination", so a power-off deletes everything, and the last save runs during the shutdown.
3. A watcher on this machine (started by `up`) sends ntfy to `paperplane`: when the box is up, 15 minutes before the lease ends, when it is gone or taken back, and when it has been unreachable for 10 minutes. It closes the session in the ledger. The box admits SSH from this machine's public address only. When that address changes (the home connection reconnects at night), the first SSH call that fails (the watcher's, within a minute) admits the new address and says so; `status` says whether the box admits this machine when it does not answer.

`status` reports instances with the tag but without a record on this machine. The tool acts only in Stockholm and Paris and terminates only instances with the tag `paperplane-box`. The owner's other projects have machines in the same AWS account (Frankfurt, `scribetech-*`): never touch those, and never add `eu-central-1` to `REGIONS`.

## Costs

The ledger is `~/.local/state/paperplane/cloud-box/ledger.jsonl`, outside git. A session's cost is AWS's spot price history integrated over its lifetime (spot bills per second), plus the disk (gp3 per GB-month) and the public IPv4 address (0.005 USD/h). The budget check adds the bucket's storage for a whole month (0.024 USD per GB-month). These are AWS's prices computed by the tool; the AWS bill arrives a day later and is the final word.

Typical: a class-0 box at 0.50 USD/h spot costs about 0.54 USD/h with disk and address; an all-night run of 10 hours about 5.40 USD.

## Measured (2026-12-11, c6i.16xlarge, Paris)

| Job, from a cold slot | Box | Locally |
|---|---|---|
| copy + `cargo test -p paper-fold` | 25 s | |
| `cargo clippy --workspace --all-targets` | 44 s | |
| `cargo test -p paper-flight` | 1 min 30 s | 29 min for the test stage under the load of 2026-12-11 |
| `trunk build --release` + `chromium-software` (10 tests) | 3 min 14 s | |
| provisioning, all tools | about 6 min | |
