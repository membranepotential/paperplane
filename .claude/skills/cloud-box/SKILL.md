---
name: cloud-box
description: The rented CPU machine of the paperplane repo - an AWS spot instance with 64 vCPUs that works as remote build slots through tools/cloud-box. Covers who may start and stop it (the main session only), how an agent runs a build, test, Julia simulation or the browser tests' software project there (`tools/cloud-box run --slot N -- COMMAND`), what to do on exit 75 and 76, the lease, the idle guard, the budget of 10 to 20 euros a month and the cost ledger. Use before starting or stopping the box, before sending work to it, when an ntfy alert about it arrives, when a session starts while the box may still be up, and whenever someone asks what the box costs.
---

# The cloud box: remote build slots on a rented machine

`tools/cloud-box` rents one AWS spot instance with 64 vCPUs, 128 GB memory and a 250 GB disk, in Paris (`eu-west-3`) or Stockholm (`eu-north-1`), whichever is cheaper per core when it starts. It costs about 0.35 to 0.90 USD an hour while it runs, and nothing after it is gone. The tool's own help (`tools/cloud-box --help`, the comment at its top) is the reference for every command; this skill gives the rules.

It is for work that needs processors: clippy, the tests of `paper-geom`, `paper-fold`, `paper-flight` and `paper-cli`, flight sweeps, fuzz runs, the flow simulation in Julia, the browser tests' `chromium-software` project. It has no graphics card: `paper-app` and `paper-render` tests that compare stored pictures, and the GPU browser profiles, stay local. **The last full `tools/check` before a merge runs locally;** a result from the box is advisory, because a different machine can flip a sensitive flight test.

## The three rules

1. **Only the main session starts, extends and stops the box** (`up`, `extend`, `provision`, `down`). An agent never does, and `run` never starts it.
2. **The box is on only while work is queued for it.** Start it when a batch of work is ready, `down` it when the batch is done or when the next use is more than an hour away. Before the session ends, or before a long pause, run `tools/cloud-box down` and see "nothing of the box is left in AWS".
3. **The budget:** 10 euros a month is the target, 20 the limit. `up` and `extend` refuse a lease that would cross the limit; over the target they print a note. Above 20, ask the owner. The ledger counts USD as euros, which errs on the safe side.

## For an agent: running work on the box

The main session says in the brief which slot (1 to 8) the agent uses. Then, from anywhere in the agent's worktree:

```sh
tools/cloud-box run --slot 3 -- cargo test -p paper-flight
tools/cloud-box run --slot 3 -- cargo clippy --workspace --all-targets -- -D warnings
tools/cloud-box run --slot 3 --pull tools/flow-sim/out -- julia --project=tools/flow-sim tools/flow-sim/run.jl
tools/cloud-box run --slot 3 -- bash -c 'trunk build --release && cd web-tests && pnpm install --frozen-lockfile && pnpm exec playwright test --project chromium-software'
```

`run` copies the worktree's files to `/work/slot-N` on the box, uncommitted ones included. It never copies `library/` (copyrighted material), `target/`, `.claude/`, `dist/` or `node_modules`, so a job that needs a file from those builds it or gets it another way. The command runs in the same relative folder, with the slot's own build folder (`/work/target/slot-N`), sccache shared by all slots, and the same `APP_PORT` and `PROBE_PORT` as the local slot. The output streams back, and `run` exits with the command's exit code. `--pull PATH` copies a result path back into the worktree afterwards.

| Exit | Meaning | What to do |
|---|---|---|
| the command's | the command ran | read its output as usual |
| 75 | no box is up, it is still being provisioned, or it does not answer | run the same command locally: `tools/in-slot N COMMAND`. Do not wait for the box, and do not start it |
| 76 | another job holds this slot on the box | you used a slot that is not yours: report it; do not take another slot on your own |

The job runs detached on the box. If the connection drops (or a tool call times out), the job goes on: `tools/cloud-box log JOB --follow` attaches again and ends with the job's exit code; `run` prints the job's name first. For work longer than about 8 minutes, start it with `--detach` and follow it with `log JOB --follow` in a background shell. `tools/cloud-box cancel JOB` stops a job; `pull --slot N PATH` copies a path back at any time.

When a lease is about to end, `run` warns. Tell the main session; never write the box's lease file yourself.

## For the main session: the box's life

```sh
tools/cloud-box up --hours 3      # starts it, then provisioning (5 to 10 min) runs on the box
tools/cloud-box log provision --follow
tools/cloud-box status            # up or down, lease, cost so far, running jobs, load, disk
tools/cloud-box extend 2          # two hours more, up to 12 hours after boot
tools/cloud-box down              # terminate; verifies nothing is left in AWS
tools/cloud-box ledger            # every session with its cost, and the months
```

- **Before `up`:** the AWS session must be valid. When a command says "the AWS session has expired", send one ntfy to the owner (topic `paperplane`) asking for `aws sso login`, and work locally meanwhile. A box that is up turns itself off without AWS access; only `up`, `down`, `status` and the watcher need it.
- **The lease:** 3 hours by default, at most 12 hours after boot. An all-night run takes `up --hours 10`. The box powers itself off at the lease's end, mid-job or not, so extend before it ends. The watcher sends an ntfy 15 minutes before.
- **Register it:** while the box is up, `STATUS.md` `Now` has one line for it (instance type, lease end, which slots belong to which agent). Remove the line at `down`.
- **Slots:** give each agent its own slot number, the same as its local slot. Two agents never share a slot.
- **Spot capacity:** `up` tries the six best offers in order. If none launches, try again later or pass `--region`/`--type`. AWS can take a spot box away at any time; the watcher then reports it, and the jobs on it are lost: run them again locally or on a new box.
- **New tools on the box:** add one step to `tools/cloud-box-provision.sh`, commit it, then `tools/cloud-box provision` on a running box (or the next `up` installs it). Versions beside the compiler come from `mise.toml`; Rust, sccache and Julia are pinned in the provisioning file.

## What switches the box off

Nobody has to remember the box, but `down` is still the plan:

1. `down` terminates the instance and checks that no instance and no volume with the tag `paperplane-box` is left.
2. On the box, a timer runs every minute and powers the box off when the lease ends, after 30 minutes without a job and with a load below 1, and 12 hours after boot at the latest (also a scheduled `shutdown`). The instance was launched with "shutdown terminates" and its disk with "delete on termination", so a power-off deletes everything and nothing bills afterwards. Tested on 2026-12-11: lease set to one minute ahead, the instance was terminated and the watcher closed the ledger row.
3. A watcher on this machine (started by `up`) sends ntfy to `paperplane`: when the box is up, 15 minutes before the lease ends, when it is gone, and when it has been unreachable for 10 minutes. When the box turned itself off, it closes the session in the ledger.

`status` reports instances with the tag but without a record on this machine; `down` then terminates the recorded one, and any other must be looked at by hand (`aws ec2 describe-instances --region eu-west-3 --filters Name=tag:paperplane-box,Values=1`).

The tool acts only in Paris and Stockholm and terminates only instances with the tag `paperplane-box`. The owner's other projects have machines in the same AWS account (Frankfurt, `scribetech-*`): never touch those, and never widen `REGIONS` to `eu-central-1`.

## Costs

The ledger is `~/.local/state/paperplane/cloud-box/ledger.jsonl`, outside git. A session's cost is AWS's spot price history integrated over its lifetime (spot bills per second), plus the disk (gp3 per GB-month) and the public IPv4 address (0.005 USD/h). For a box that turned itself off, the end is the watcher's last sight of it plus one minute. These are the prices AWS charges, computed by the tool; the AWS bill arrives a day later and is the final word (Cost Explorer, Billing console).

Typical: a 64-vCPU Intel box at 0.32 USD/h spot costs 0.36 USD/h with disk and address; an all-night run of 10 hours about 3.60 USD. The target of 10 a month buys about 25 such hours.

## Measured on the first box (2026-12-11, c6i.16xlarge, Paris)

| Job, from a cold slot | Box | Locally |
|---|---|---|
| copy + `cargo test -p paper-fold` | 25 s | |
| `cargo clippy --workspace --all-targets` | 44 s | |
| `cargo test -p paper-flight` | 1 min 30 s | 29 min for the test stage under the load of 2026-12-11 |
| `trunk build --release` + `chromium-software` (10 tests) | 3 min 14 s | |
| provisioning, all tools | about 6 min | |
