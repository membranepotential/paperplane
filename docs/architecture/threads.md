# Architecture: threads

**A design that is not built.** Written 2026-12-13 for [request 203](../REQUESTS.md#r203). Step [Q4](../ROADMAP.md#step-q4) of the roadmap builds it, in the throw lane after step [A3](../ROADMAP.md#step-a3), once the profile of that step has given the numbers to measure against (see [Where it is built](#where-it-is-built)). Until then the program steps every flight, the scan for "can fold up" and the series of 20 throws in the frames of the main thread, and only the native bending model runs on a thread of its own ([D73](../interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending), [D77](../interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)).

The flight moves off the frame. Natively a second thread, the **flight thread**, runs the flight in view, prepares each plane for flight and hands the many independent test throws to a rayon pool. In the browser a web worker runs the same job code and talks to the page by messages. The screens see one type, `Beside`, the same on both targets; it sends jobs and hands the results to the frames. The main thread keeps everything the player sees: window, input, egui, renderer, journal, and every value a screen shows.

Decisions on this page:

- [D133: The flight runs beside the screen and talks to it by messages](#d133-the-flight-runs-beside-the-screen-and-talks-to-it-by-messages)

Related: the pure core that makes the flight movable ([D4](README.md#d4-pure-core-and-thin-shell)); the input record and exact replay ([D64](logging.md#d64-the-input-record-holds-every-call-into-the-core)); the bending model beside the frames ([D73](../interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending)); the scan for "can fold up" and its costs ([D77](../interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at), [D80](../interface/README.md#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps)); the build of the web version ([architecture](README.md)).
Back to the [architecture page](README.md) or the [docs index](../README.md).

## Terms

| Term | Meaning |
|---|---|
| **Main thread** | The thread that runs the window's event loop, egui, the renderer, the journal and the screens. In the browser it is the page's thread. |
| **Flight thread** | Natively: one long-lived thread that runs jobs for the main thread. In the browser its place is taken by one web worker. |
| **Job** | One piece of work sent to the flight thread: prepare a plane, fly a throw, scan for a mark, fly a series. A job is a pure function of what the message carries. |
| **Ticket** | The number the main thread gives a job when it sends it. Every result carries its ticket. The core counts tickets, so the same session gives the same tickets. |
| **Arrival** | A result that the main thread hands to the screens. Arrivals are taken once, before a frame, never during one. |
| **Delivery rule** | When an arrival is handed over: `Live` (as soon as it is done), `Replayed` (at the frame the input record names) or `Paced` (at a frame fixed by the work's size, as today). |
| **Shortfall** | A frame of a flight in view that wanted more steps than had arrived. The frame shows what has arrived; the journal records the shortfall. |

## The answer first

| Work | Native program | Browser |
|---|---|---|
| Window, input, egui, renderer, journal, screen state | Main thread | Main thread |
| Shaping while a slider moves (4 ms in release for The Champ) | Main thread, as today | Main thread, as today |
| The flight model and handling of a plane (`Airframe::new`, 5 to 18 ms) | Flight thread; the main thread gets them shared | Main thread, as today (cheap, and both sides need them) |
| The stiffness and the bending model (29 to 254 ms and 0.1 to 1.5 s) | Flight thread | Worker |
| The flight in view (0.8 to 3.6 ms of steps per frame, 1.3 to 4.3 ms with bending paper) | Flight thread, run ahead of the frames | Worker |
| The scan for "can fold up" (up to 170,843 steps) | Flight thread, its test throws on the rayon pool | Worker, one test throw after another |
| The series of 20 throws | Rayon pool, all 20 at once | Worker, one after another |
| Fallback when the flight thread or worker does not start | Jobs run in the frames, exactly as today | Jobs run in the frames, exactly as today |

![The threads natively and in the browser, and one frame of a flight](figures/threads-layout.svg)

**What threads can and cannot speed up.** A flight is a chain of steps: each step needs the state the step before it left. No number of threads makes one flight finish sooner. Threads speed up three other things:

- **Work beside the frame.** The steps of the flight in view, the bending model and the stiffness leave the main thread. A frame then costs only input, egui and drawing.
- **Many flights at once.** The 20 throws of a series and the test throws of a scan are independent of each other, so a pool of threads flies them side by side.
- **No frames for work nobody watches.** The scan runs while the window sleeps. Today it keeps the window drawing for up to half a minute ([weakness 36](../WEAKNESSES.md#w36)).

## The native program

### Which threads exist

| Thread | Started | Owns | Never touches |
|---|---|---|---|
| Main thread | By the system | The window, egui, the renderer, the journal, the core's state: the screens, the plane in work, the airframes the screen holds, the marks, the flights shown | The physics steps of a flight, the stiffness, the bending model |
| Flight thread | Once, when the core is created | A cache of the values it derives from a plane (flight model, handling, stiffness, bending model), for the last 16 planes as `Airframes` keeps today; the flight in view; the queue of jobs | Anything the screen shows: it only answers |
| rayon pool | At the first batch | Nothing beyond one job: a test throw or a throw of a series | The cache: it gets what it needs shared by `Arc` |

The flight thread holds no state that a screen shows. Every value the player sees is on the main thread and changes only when an arrival is taken before a frame. That is what keeps replay exact ([Replay](#replay-and-the-session-log)).

### Where rayon is used, and where a channel is the simpler tool

- **A channel** connects the main thread with the flight thread: one channel of jobs in, one channel of results out (`std::sync::mpsc`). The main thread never blocks on it: it takes what has arrived with `try_recv`. The flight thread blocks on its channel of jobs while it has nothing to do, so it costs no processor time when idle. A channel moves Rust values: nothing is copied into another format, and the bending model crosses as an `Arc`.
- **rayon** flies independent flights in parallel. The 20 throws of a series are a `par_iter` over the throw's index; each throw is `scattered(base, seed, index)`, as today, and the results are collected in index order. The test throws of a scan are flown in batches: the three test throws of a speed (exact, error to the right, error to the left), and on a machine with more cores the next speeds of the scan's steps ahead of need. The scan then takes the slowest speed that folds the plane up by the same rule as today, so the mark is the same whatever the number of threads. A batch that turns out not to be needed (a faster speed after one that folded up) is thrown away.
- **No rayon** for the flight in view (one chain of steps) and for the bending model (one call of `FlexModel::new`). The flight thread runs them itself.
- **The pool's size** is the number of cores minus two, at least one: one core for the main thread, one for the flight thread. The owner's machine has 12, so the pool has 10.

### The flight in view

The main thread sends `Fly` when the player throws. The flight thread runs the whole flight as fast as it can, far ahead of what is shown, and sends the kept states in chunks (every few milliseconds of its work). A flight of 3 s is 6,000 steps of 0.5 ms (`PHYSICS_DT`) at 10 to 45 µs each: natively it is done within 60 to 270 ms of the throw, while the frames show its first 3 s.

Each frame works out how many steps it wants to show, by the same rule as today: the frame's `dt` times the release pace, at most 80 steps (`STEPS_PER_FRAME`). It shows the smaller of what it wants and what has arrived. Natively what has arrived is ahead after the first frame. If it is not, the frame shows what it has (the flight plays in slow motion for that frame, as on a slow device today) and the journal records the shortfall. The frame never waits.

Skipping to the end ("Click or press Space to skip") then shows the end as soon as it has arrived, which natively is at once.

## The browser

### Two ways to have a second thread

Research of 2026-12-13, as found by the main session (this page could not reach the network to check it again):

- **Shared memory.** WebAssembly threads in a browser are web workers that share one memory (a `SharedArrayBuffer`) and use atomic instructions ([web.dev, "Using WebAssembly threads from C, C++ and Rust"](https://web.dev/articles/webassembly-threads)). A page gets a `SharedArrayBuffer` only when it is cross-origin isolated: it is served with `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp` ([web.dev, COOP and COEP](https://web.dev/articles/coop-coep)). The main thread of a page may not block on a wait. In Rust this needs a nightly compiler: the target features `atomics` and `bulk-memory` and a standard library rebuilt with `-Z build-std` ([docs of `wasm-bindgen-rayon`](https://docs.rs/crate/wasm-bindgen-rayon/latest)); the tracking issue for WebAssembly atomics is open ([rust-lang/rust#77839](https://github.com/rust-lang/rust/issues/77839)), and a pull request of `parking_lot` of September 2026 says stable rustc never sets the feature ([Amanieu/parking_lot#538](https://github.com/Amanieu/parking_lot/pull/538)). `std::thread` does not work on `wasm32-unknown-unknown`. GitHub Pages cannot set the two headers; a service worker (`coi-serviceworker`) can add them on the client, with a reload on the first visit ([gzuidhof/coi-serviceworker](https://github.com/gzuidhof/coi-serviceworker); [GitHub community discussion 13309](https://github.com/orgs/community/discussions/13309)).
- **Messages.** A web worker runs its own instance of a WebAssembly module and talks to the page by `postMessage`. It works on a stable compiler and on every host. The two sides share no memory, so what they exchange is copied or transferred ([Rust forum](https://users.rust-lang.org/t/rust-wasm32-webworker-parallelism-messaging-primitives/77656); the crate `wasmworker` does this with serialized messages, [docs.rs](https://docs.rs/crate/wasmworker/latest)).
- **Unverified:** which versions of Safari give a `SharedArrayBuffer`.

### The comparison under the owner's constraints

The owner's constraints ([request 203](../REQUESTS.md#r203)): native first; the host is open, so the two headers are no obstacle; a nightly compiler is possible, but he is unsure; the threading must not make the program slower.

| | Messages | Shared memory |
|---|---|---|
| Compiler | Stable, the same as natively | A pinned nightly for the web build, with `-Z build-std` |
| Host | Any, GitHub Pages too | Needs the two headers, or `coi-serviceworker` and a reload |
| What crosses per frame of a flight | A chunk of kept states: about 4 states of about 120 bytes, serialized | Nothing: the page reads the states in place |
| What crosses once per plane | The fold program in (already serializable), the bending model out (about the size of the model; see measurement M4) | Nothing |
| Memory | A second instance: its own code and its own heap; the bending model twice | One heap |
| Blocking | The page never waits; it shows what has arrived | The page still may not block on a wait, so it shows what has arrived too |
| The same code as natively | The job code and the message types; only the transport differs | The threads and channels; plus rayon through `wasm-bindgen-rayon` |
| Risk | Serialization time of the bending model | Nightly breakage, `build-std`, header problems, Safari |

**The pick: messages.** The work moves in coarse pieces: a whole flight, a whole scan, a bending model once per plane. What crosses per frame is a few hundred bytes. Shared memory saves copying that is small, and costs a second compiler, a rebuilt standard library and two headers on every host. It would also not let the page block, which is the one thing shared memory would add for a design like this one.

**The measurement that would reverse it** (M4 below): the time to serialize, post and read back the bending model of The Champ, and a chunk of states, in a browser tab. If the bending model takes more than about 100 ms to cross, or a chunk more than 1 ms, the worker sends the bent shape of each kept state instead of the model (the main thread then never needs the model). Only if that fails too is shared memory worth its cost.

### What the native design already respects so that the browser follows

- **Jobs are messages, not shared state.** Natively the messages move through channels without serialization, but they are the same enum that the browser serializes. No job reads a value that is not in its message or in the flight thread's cache. So the worker needs no other protocol.
- **The flight thread owns no state the screen shows.** In the browser the worker cannot be read from the page; natively the design does not read it either.
- **The main thread never blocks on the flight thread** in the live program. The page may not block, so the native program does not either; a frame that lacks a result shows what it has.
- **Work runs in slices.** A web worker receives a message only between tasks. So the browser's worker runs a job in slices of a few milliseconds and yields in between, so that a `Cancel` or a new `Fly` gets through. Natively the flight thread checks a cancel flag between chunks; the same job function takes a "go on?" check in both cases.
- **No rayon in the job code itself.** The job code asks one function of `Beside` to fly a list of throws. Natively that function uses rayon; in the browser and in the fallback it loops. rayon is a native-only dependency of `paper-app`.

### Nightly, beta and stable

The beta channel is the next stable release under test. It does not allow unstable features either, so it does not help: `atomics` and `-Z build-std` need nightly.

Teams that need a nightly feature pin one dated nightly (such as `nightly-2026-12-01`) for the one build that needs it. Here that would mean: the native program, its tests, clippy and the checks stay on stable; only the web build (trunk's call of cargo for `wasm32-unknown-unknown`) uses the pinned nightly, set in `mise.toml` and in `tools/check`'s web stage. What it risks:

- **Two compilers** on every machine and in every build slot: a second toolchain download, a second sccache cache, a second set of build folders.
- **Code that compiles on one and not the other.** Clippy and the tests run on stable, the browser build on nightly; a lint or a feature that differs shows only in the web build.
- **Breakage when the pin moves.** `-Z build-std` and the wasm atomics are unstable; moving the pin forward (for a new wgpu or wasm-bindgen) can break the build for days.
- **`cargo deny`, CI and the dependency rules** would have to know both toolchains.

With messages the program needs no nightly. The point stays open only for the case that M4 reverses the pick.

## The one abstraction

`Beside` is the type the rest of `paper-app` sees, natively and in the browser. It lives in a new module of `paper-app` (`src/beside/`). No new crate and no new arrow between crates: the job code calls `paper-fold` and `paper-flight`, which `paper-app` already depends on. The browser's worker is a second binary of `paper-app` (`paperplane-worker`, built for `wasm32` only), which uses the job code and nothing of the window, so its instance does not carry wgpu or egui. Trunk builds a worker binary with `data-type="worker"` in `index.html` (unverified from this page; `index.html` already uses `data-type="main"`).

### What it offers

| Call | What it does |
|---|---|
| `send(job) -> Ticket` | Sends a job and returns its ticket. Never blocks. |
| `cancel(ticket)` | The result of that job is not wanted. The flight thread stops it at its next check; an arrival with that ticket is dropped. |
| `take() -> Vec<Arrival>` | Called by the core once before each frame, as `Files::take_answered` is today. It hands over what the delivery rule allows for this frame, in ticket order. |
| `flight(ticket) -> &[RigidState]`, `flown_until(ticket) -> usize` | The kept states of a flight in view that have arrived, and how many steps that covers. |

The shell creates the platform's `Beside` and hands it to the core, as it hands it the store today (`attach_storage`): a threaded one natively, a worker one in the browser, an inline one for the fallback. The journal's `Recorder` wraps it, as it wraps the store in `TapedStore`, and records every arrival.

### Who owns which state

- **The main thread** owns every value a screen shows: the airframe of the plane in view (its handling and flight model, shared by `Arc` natively), the readiness of its bending model, the marks "can fold up" with their scans' progress (`FoldSpeeds`), the flight in view as far as it has been shown, the series' finished throws.
- **The flight thread** owns only values it derives from a fold program, and the work in progress. It could be thrown away at any moment and started again from the messages: that is the test of the rule.
- **The scan becomes a pure job.** Today `FoldSpeeds` keeps the scan's progress and one test throw in the air between frames. In this design the main thread keeps the scans' results; a `Scan` job carries the case and what is known (a speed that already folded the plane up, from a throw of the player's) and answers with the mark. A throw of the player's that folds up lowers the mark on the main thread at once, as today, and sends a new `Scan` for the speeds below it.

### The messages

Jobs, from the main thread to the flight thread:

| Message | Fields |
|---|---|
| `Open` | The plane's key (a number the core gives each plane it opens), its fold program, the hall's air (`Environment`). The flight thread derives the geometry, the flight model, the handling, the stiffness and the bending model, and keeps them in its cache. |
| `Fly` | The ticket, the plane's key, the throw (`ThrowParams`), the paper (stiff or bending). |
| `Scan` | The ticket, the plane's key, the case (release angles and paper), the lowest speed known to fold the plane up, if any. |
| `Series` | The ticket, the plane's key, the base throw, the seed, the paper. |
| `Cancel` | The ticket. |

Results, from the flight thread to the main thread:

| Message | Fields |
|---|---|
| `Prepared` | The plane's key; natively the flight model and handling (`Arc`); in the browser the handling only, since the page works out its own flight model. |
| `Bendable` | The plane's key; the bending model (`Arc` natively, serialized in the browser) or why the plane cannot bend (`Unbendable`). |
| `Flying` | The ticket, the number of the first step in the chunk, the kept states (`RigidState`), and with bending paper the shape at each kept state (`flex::Shape`). |
| `Landed` | The ticket, how the flight ended (`End`), the flight report (`FlightReport`). |
| `Marked` | The ticket, the case, the mark (a speed or none), the number of test throws flown. |
| `SeriesThrow` | The ticket, the throw's index, the flown throw (its kept states and report). |
| `Failed` | The ticket, the error (`SimulationError`), or a panic of the job with its message. |

**Types that must become serializable**, for the browser only (natively nothing is serialized): `RigidState`, `Environment`, `Ending` and `End`, `SimulationError`, `FlexError`, and `Deserialize` for `ThrowParams`, `Handling`, `FlightReport` and `flex::Shape`, which already derive `Serialize`. The bending model `FlexModel` and its `Structure` only if measurement M4 keeps the model crossing. `FoldProgram` already reads and writes, so a plane crosses as its program, not as a `PlaneGeometry` ([D6](../folding/README.md#d6-the-fold-program-is-the-only-stored-state)): the worker folds it again, in 0.3 ms for the dart. The vector types of glam need its `serde` feature, which is set in the workspace's `Cargo.toml`, a frozen file: the main session changes it.

## Every piece of slow work and where it goes

| Work | Cost today | Where it goes | What the player gains | Order |
|---|---|---|---|---|
| The bending model (`FlexModel::new`) | Natively 0.1 to 1.5 s on its own thread, taken after 1.0 s of frames ([D73](../interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending), [D77](../interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)); in the browser one frame of 0.3 to 1.0 s ([weakness 35](../WEAKNESSES.md#w35)) | Flight thread, worker | Natively a throw waits only as long as the work takes, not a fixed second; in the browser no frozen frame | 1 |
| The stiffness and the flight model (`Airframe::stiffen`, `Airframe::new`) | 29 to 254 ms and 5 to 18 ms natively; 210 to 380 ms for the frame that does both for the Classic dart in the browser ([paper-app README](../../crates/paper-app/README.md)) | Flight thread, worker (the flight model stays on the page in the browser) | The Throw step opens without a slow frame even when the player did not look at the plane first | 1 |
| The scan for "can fold up" | 100 steps a frame, 2.5 to 4.7 ms natively, up to 1,946 frames (half a minute) for The Stable with stiff paper ([D77](../interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at), [D80](../interface/README.md#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps), [weakness 36](../WEAKNESSES.md#w36)) | Flight thread and rayon pool; worker | The mark natively within seconds (170,843 steps, 4 to 8 s of one core's work for The Stable, shared by the pool), and the window can sleep meanwhile | 2 |
| The series of 20 throws | Up to 600 steps a frame by `series_budget`, frames of about 30 ms | rayon pool; worker | Natively 20 throws in about the time of the longest one | 3 |
| The flight in view | 80 steps a frame, 0.8 to 3.6 ms; with bending paper 1.3 to 4.3 ms natively, about 10 ms in the browser where a bending flight plays at about 28 frames a second ([weakness 73](../WEAKNESSES.md#w73)) | Flight thread, worker | Shorter frames: natively a margin for the drawing of a bent Champ (6.7 ms); in the browser possibly the frame rate of stiff paper (see M3) | 3 |
| Shaping while a slider moves | 4 ms in release, 38 ms in debug for The Champ ([folding](../folding/README.md)) | Stays on the main thread | Nothing to gain natively: the drag needs the new shape in the same frame, and a round trip would add a frame of delay | Not moved |
| Drawing, including the layers of a bent plane (up to 25 ms for The Champ) | Renderer | Stays on the main thread: wgpu and the window live there | | Not moved |
| The gallery's pictures | One render per frame | Stays (GPU) | | Not moved |

## Replay and the session log

The rule of the project: the same build on the same machine replays a recorded session to the same states ([D64](logging.md#d64-the-input-record-holds-every-call-into-the-core)); a faster algorithm may give up bit-for-bit repetition if its decision record says so. [D77](../interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at) and [D80](../interface/README.md#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps) rejected the scan on a thread because its result would arrive at a moment the input record does not hold. This design keeps exact replay by treating an arrival as input.

**The rule.** A result of a job is a pure function of the job's message. Only the moment of its arrival depends on the machine. So the journal records the moment, and a replay delivers the result at that moment.

| What | Consumed by | Recorded |
|---|---|---|
| The flight in view | Simulated time: the steps a frame shows follow from the recorded `dt`, as today | A shortfall: the frame and the steps it showed, when fewer had arrived than it wanted. Natively there should be none (measured by M1) |
| The bending model, the stiffness, the flight model | Their arrival | `arrived`: the ticket and the frame |
| A mark of the scan | Its arrival | `arrived` |
| A throw of a series | Its arrival | `arrived`, one per throw |

The input record gets one new feed, `arrived`, with the ticket, the kind of result and, for a shortfall, the steps shown; the journal's format goes to 9. The core takes arrivals before a frame, never during it, so the feed sits between two `frame` feeds.

**The three delivery rules.**

- **`Live`**, the real program: an arrival is handed over before the first frame after it is done.
- **`Replayed`**, a replay of a format 9 session: an arrival is handed over before the frame that the record names. If the replay's own work is not done by then, the replay waits for it (a replay runs headless and natively, where waiting is allowed). A flight shows exactly the steps the record names.
- **`Paced`**, the random player, the headless test runner, the tests, and replays of sessions of format 8 and older: an arrival is handed over at a frame fixed by the work's size, the same frame as today. The bending model after 1.0 s of frames (`READY_AFTER`); a mark after its test throws' steps at 100 a frame and one frame per started test throw; a series' throws by `series_budget`; a flight in view at the steps it wants. The frame waits for the work if it is not done. So older sessions still replay, and a seed of the random player gives the same run on every machine.

`Paced` is today's timing written as a delivery rule. That makes the first round of the build plan provable: with `Paced`, every existing test, golden picture and recorded session gives what it gives today.

**The random player** keeps `Paced`: its frames already take the time of their steps ([D80](../interface/README.md#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps)), and its runs must not depend on the machine. A second ignored test drives it with `Live` and records, then replays the record with `Replayed` and compares every frame, as `tests/journal_replay.rs` does today.

**The headless test runner** uses `Paced` by default. A test that wants the live behaviour asks for `Live` and then may not compare frames by number, only states (a mark stands, a flight landed).

## What it costs and what can go wrong

### The costs of threading, natively

| Cost | Where | Size |
|---|---|---|
| Taking arrivals | Once per frame, `try_recv` on a channel | A fraction of a microsecond when empty |
| Copying kept states | Each chunk of a flight moves a `Vec` of states; the main thread appends it to the flight it shows | About 4 states of about 120 bytes per frame of real time |
| The bending model | Shared by `Arc` | No copy |
| Locks | None held across a frame. The cancel flag is an atomic. Today's `Job(Arc<Mutex<Work>>)` goes | |
| Waiting | None in `Live`. In `Paced` and `Replayed` the frame waits for due work (tests and replays only) | |
| Starting | One thread when the core starts; the rayon pool at its first batch | Well under a millisecond and a few milliseconds, once |
| Competition for cores | The flight thread and the pool run beside the main thread; the pool is cores minus two | On a machine busy with builds the flight thread can fall behind: shortfalls show it |
| Counting builds | `flight::builds()` counts per thread (a `thread_local`); tests that count builds must ask the flight thread | |

### The measurements that prove nothing got slower

Each measured natively, release build, on the owner's machine with no other build running, five runs, the median compared; before and after a round, interleaved:

| Name | What | Before |
|---|---|---|
| M1 | The frame time of the throw screen during a flight (mean, 95th percentile, longest): Classic dart, The Champ, The Basic, each with stiff and bending paper; and the count of shortfalls | Today's `Core::frame` per frame, measured by a new ignored test beside `start_times` in `tests/shell.rs` |
| M2 | The time of one flight: from `Fly` to `Landed`, in wall time and in steps per second, for the same six cases | Today's `Flight::run` over the whole flight (`the_flights_of_the_gallery_planes_are_printed`) |
| M3 | The time from entering the Throw step until the mark stands (The Stable, stiff, 10° up) and until the bending model is taken (Nakamura lock); in the browser also the longest frame of entering the Throw step and the frame rate of a bending flight | [D77](../interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at)'s table, `the_mark_holds_over_the_sweep`, the browser test of the Stable's mark |
| M4 | Browser only: bytes and milliseconds of the bending model of The Champ, and of a chunk of states, through serialize, `postMessage` and read back | None |
| M5 | Browser only: the start time of the worker and the memory of its instance after preparing The Champ; on the phone profile too | None |

**A round that makes M1 or M2 worse is not merged.** Worse means a median more than 5 % above before, or a 95th percentile of M1 above before. M2 is the guard against a flight thread that runs a flight slower than the frame did (a busy core, a cache miss on the other core): one flight must take as long as before.

### What can go wrong

- **A second instance in the browser.** The worker has its own code and heap: the job code of `paper-fold` and `paper-flight` without wgpu or egui, and its cache of up to 16 planes with their bending models. The bending model of a plane is then on both sides. M5 measures it; on a phone the cache can keep fewer planes.
- **Start-up.** The worker loads and compiles its module when the page starts, beside the page's own. The first `Open` waits in its queue until the worker says it is ready; the page goes on drawing.
- **A worker that does not start.** If creating the worker throws, its module fails to load, it reports an error, or it does not say ready within 5 s, `Beside` switches to inline: the same job functions run in the frames, with today's budgets (100 steps a frame for a scan, 80 for a flight, the bending model in one frame). That is the program as it is today. The event log gets one `beside` event with the reason. The flight thread natively falls back the same way if it cannot be spawned or panics; a panic of a job is reported as `Failed` and, being the program's own fault, also as a `panic` event.
- **A result for a plane the player has changed.** Each job names its plane's key; the core gives a new key when the plane changes. The main thread cancels the jobs of a plane it leaves and drops every arrival whose ticket it has cancelled or whose plane is no longer the one in view. While a slider moves nothing is sent: a plane is opened on the flight thread when the player rests on it or enters the Throw step, as `Airframes::prepare` does today ("nothing is worked out while the player is busy").
- **The phone.** A phone has fewer and slower cores. The worker takes one; the page keeps the other. A scan in the worker uses a core for as long as it uses today, but the screen does not draw meanwhile, so it costs less battery than today. Which versions of Safari on the phone run a WebAssembly module in a worker is not verified here.
- **A thread that falls behind.** Natively on a loaded machine the flight in view can come short. The frame then shows slow motion for a moment, as a slow device does today, and the journal says so.

## More cores later

This design leaves three doors open without going through them:

- **Several workers in the browser.** The jobs are messages and the test throws of a scan and the throws of a series are independent. A pool of workers with the same protocol could fly them side by side; `Beside` would hand a list of throws to the pool instead of to one worker. The cost is one more instance per worker (M5).
- **More of the scan at once natively.** The pool can run more speeds of the scan ahead of need, up to the whole slider (47 speeds from 2 to 25 m/s, 141 test throws). The mark stays the same, because the rule picks the slowest speed that folds up.
- **A mark for more angles.** With idle cores the scan could run for the neighbouring angles before the player aims there. This changes what the screen offers, so it is a question for the interface, not for this design.

## D133: The flight runs beside the screen and talks to it by messages

**Decision.** (2026-12-13, [request 203](../REQUESTS.md#r203); not built.) The physics of `paper-app` runs beside the main thread: natively on one flight thread with a rayon pool for independent flights, in the browser on one web worker. One type, `Beside`, sends jobs and hands results to the frames on both targets. Jobs and results are messages: natively Rust values in channels, in the browser serialized through `postMessage`. The main thread owns every value a screen shows; an arrival is taken only before a frame and is recorded in the input record, so a session replays exactly. If the flight thread or the worker cannot run, the jobs run in the frames as before.

**Why.**

- The owner asks for a thread for the interface and one for the flight, and for using the machine's resources ([request 203](../REQUESTS.md#r203)).
- The core crates are pure ([D4](README.md#d4-pure-core-and-thin-shell)), so a flight is a function of a fold program and a throw. It can run anywhere and give the same states.
- Messages are the one protocol that runs on a stable compiler, on any host, natively and in the browser. Natively they cost nothing extra: channels move values, and an `Arc` shares the bending model.
- Recording arrivals keeps [D64](logging.md#d64-the-input-record-holds-every-call-into-the-core)'s exact replay without a fixed wait like today's 1.0 s for the bending model or a budget of 100 steps a frame for the scan.

**Rejected.**

- **Shared memory threads in the browser** (`wasm-bindgen-rayon`): a pinned nightly, a rebuilt standard library and two headers, to save copies of a few hundred bytes a frame. Taken up again only if M4 shows that messages are too slow.
- **A thread per job,** as the bending model has today: no shared cache, no cancelling, and no place for the flight in view.
- **The window and egui on another thread:** the window's event loop must run on the main thread on some systems and in the browser, and the renderer goes with it.
- **The whole flight worked out in the frame of the throw** and then played: it blocks that frame for up to the flight's whole cost (up to about 0.3 s for a flight of 3 s natively, far more in the browser).
- **A new crate for the jobs:** the job code is part of the shell's work (it calls the core and keeps a cache), and a new arrow between crates would buy nothing that a module and a second binary do not.
- **The scan by time per frame or on a thread without a record:** both make a session replay differently on another machine ([D77](../interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at), [D80](../interface/README.md#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps)).

**Limits.**

- One flight takes as long as before; threads cannot shorten a chain of steps.
- In the browser two threads only, and the bending model kept twice.
- Sessions of format 8 and older replay with `Paced`, so they show today's timing, not the live one.
- `Paced` tests do not exercise the live timing; the `Live` tests compare states, not frames.

When built, [D73](../interface/README.md#d73-a-switch-paper-bends-off-at-the-start-flies-the-same-throw-stiff-or-bending) ("Why the bending is worked out beside the frames"), [D77](../interface/README.md#d77-the-mark-can-fold-up-is-the-slowest-speed-a-test-throw-folds-up-at) (the moment the bending model is taken, "Rejected: the scan on a thread") and [D80](../interface/README.md#d80-what-the-scan-shows-moves-nothing-and-the-random-players-frames-last-as-long-as-their-steps) ("Work on a thread or by time per frame") are changed in the same commit.

## What stays weak

- A single flight is not faster, and with bending paper in the browser it may still be the bottleneck if the worker itself cannot keep up with real time. [Weakness 73](../WEAKNESSES.md#w73) notes that only about 0.09 of the 0.6 s per second of flight is the bending itself; where the rest goes is not known. If it is the drawing, the worker does not help.
- The frame of the page still draws a bent plane from the bending model, so the model must cross to the page once per plane (M4).
- Shaping while a slider moves stays on the frame; in the browser it costs about six times the native 4 ms.
- The rayon pool competes with builds on the owner's machine; the measurements need a quiet machine to mean anything.

## Where it is built

Step [Q4](../ROADMAP.md#step-q4) of the roadmap, "Speed", in the throw lane after step [A3](../ROADMAP.md#step-a3); the step's first part is a profile of the flight, and this design is its second. Why there: it changes `throw_stage/flight/` and `throw_stage/session.rs`, which steps [A1](../ROADMAP.md#step-a1) and [A3](../ROADMAP.md#step-a3) change, and the lane runs one step at a time. It belongs to phase Q because the player gains speed and smoothness, not a feature. It should be on `main` before step [C5](../ROADMAP.md#step-c5) turns bending on by default, because a bending flight costs the most and C5 holds weaknesses [35](../WEAKNESSES.md#w35) and [73](../WEAKNESSES.md#w73), which this step closes or measures. The browser round may follow later, by the owner's rule "native first".

### The build plan in rounds

| Round | Work | What a test proves | Weaknesses |
|---|---|---|---|
| 1. The seam | `Beside` with only the inline backend and the `Paced` rule; jobs and messages as types; the scan as a pure job; the `arrived` feed and format 9 | Every test, golden picture and the flight dump give what they give today; `journal_replay` passes; marks and frames of the sweep unchanged; M1 and M2 recorded as the baseline and not worse | None: the program is the same |
| 2. The flight thread natively, for preparing and scanning | The threaded backend with `Live` and `Replayed`; `Open` (stiffness, bending model), `Scan` with batches on the rayon pool | A live session with an early throw and a scan replays frame by frame with `Replayed`; the marks of `the_mark_holds_over_the_sweep` are unchanged; M3: The Stable's mark within 5 s natively; M1 and M2 not worse | 36 natively |
| 3. Flights natively | `Fly` for the flight in view, `Series` on the rayon pool; shortfalls recorded | A series gives the same 20 flights bit for bit as inline; a flight's kept states equal the inline flight's; M1 better during a flight, no shortfall on a quiet machine; M2 not worse | None closed; prepares 73 |
| 4. The browser worker | The second binary, serialization of the messages, the worker backend, the fallback | Browser tests: no frame over 50 ms on entering the Throw step ([weakness 35](../WEAKNESSES.md#w35)); a page whose worker is blocked falls back and still throws; M4 and M5 reported; M3 in the browser | 35; 73 if M3 shows the stiff frame rate for a bending flight, else 73 stays with its cause narrowed to drawing |

## Questions for the owner

The owner answered all three with yes on 2026-12-13, before he had read the page; the plan follows the answers.

1. **Messages in the browser, no nightly?** Yes (owner, 2026-12-13). Shared memory is taken up only if measurement M4 shows that messages are too slow.
2. **May the scan use all free cores natively?** Yes (owner, 2026-12-13). For a few seconds the fans may run up when a plane like The Stable is scanned. Recommendation: yes, the pool of cores minus two; the mark is the same either way.
3. **May a recorded session's timing differ from what the frames would have given?** Yes (owner, 2026-12-13): results may appear as soon as they are done. With `Live`, a mark or the bending model arrives when it is done, which differs from run to run; replay stays exact because the moment is recorded. Recommendation: yes; the alternative, `Paced` in the real program, keeps today's waits.
