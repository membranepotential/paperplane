# Research: what a Steam release takes

Researched 2026-12-09. A claim marked **unverified** comes from a search summary, a forum, a news article or my own reasoning, not from a primary source I read. Everything else I read at the cited page. Valve pages carry no date; I read them on the research date. Crate data comes from the crates.io API on the same day.
Back to the [docs index](../README.md). The decisions so far are in [architecture, A later release on Steam](../architecture/README.md#a-later-release-on-steam).

Summary: a Steam release is cheap in money ($100 per game) and slow in calendar time (about two months from sign-up, mostly paperwork and fixed waiting periods). A build does not have to call the Steamworks library at all. The Steam features the owner named (cloud, workshop, achievements, leaderboards) all fit our design if the platform edge in `paper-app` exists early. Three technical points need a decision now: gamepad input and the Steam Deck, sound, and the rule that the Steam library never enters the open repository. The legal points (named plane designs, fonts, EU seller data) need a lawyer.

## 1. Getting on Steam

### Steps, cost, time

Source for all rows unless noted: [Steam Direct](https://partner.steamgames.com/steamdirect), [Onboarding](https://partner.steamgames.com/doc/gettingstarted/onboarding), [Getting started](https://partner.steamgames.com/doc/gettingstarted).

| Step | What happens | Cost | Time |
|---|---|---|---|
| 1. Sign the digital paperwork | Accept the NDA and the Steam Distribution Agreement. An individual may onboard as a sole proprietor, with the legal first and last name, no alias. | 0 | Same day |
| 2. Pay the app fee | $100 USD per product. Not refundable, but Valve recoups it in a payment after the product reaches $1,000 USD adjusted gross revenue from the store and in-app purchases. | $100 | Same day |
| 3. Bank, tax, identity | Bank details (the account holder name must match the legal ID). A tax questionnaire: W-9 for US partners, W-8BEN for others ([FAQ](https://partner.steamgames.com/doc/gettingstarted/faq)). The interview takes 5 to 10 minutes. Identity check. | 0 | The Steam Direct page says 15 to 30 days for the paperwork. The onboarding page says the third-party tax check "may take up to 30 days". The FAQ says tax verification takes 2 to 7 business days. |
| 4. Prepare the title | Store page, builds, features, pricing. Content must follow the Steam Distribution Agreement and the Subscriber Agreement. | 0 | Our work |
| 5. Review | Two checklists on the app page, store presence and build. Submit the store page first. Submit at least 7 days before you want it live. Store page review takes 3 to 5 business days ([Releasing](https://partner.steamgames.com/doc/store/releasing)); the Steam Direct page says 1 to 5 days. The build needs to be mostly final, with all features of the store page. The page gives no duration for the build review. | 0 | 1 to 5 days per review, in practice more with feedback rounds |
| 6. Wait | 21 days between the app fee payment and release, for a first few titles. The "Coming soon" page must be public for at least two weeks. | 0 | At least 21 days |
| 7. Release | Valve does not release automatically. The owner presses "Release App" ([Releasing](https://partner.steamgames.com/doc/store/releasing)). Setting a price needs the "Manage pricing and discounts" permission. | 0 | Minutes |

Reading: if the owner starts the paperwork the day a public test starts, the earliest release is about 30 to 45 days later, and the paperwork is the critical path. Steamworks access (step 3 finished) is needed to create the store page. So the owner can only start the "Coming soon" two-week clock after step 3. Start step 1 to 3 early; it costs $100 and can run in parallel to the work.

Not covered by any page I read: the Steam page for a game by a person who works in the EU (see section 8).

### Revenue share

Valve's own pages that I read state no percentage. The Steam Distribution Agreement, which names the share, is shown at sign-up only. News reports from 2018 say Valve keeps 30% for revenue up to $10 million per game, 25% from $10 to $50 million, and 20% above ([PC Gamer](https://www.pcgamer.com/uk/valves-new-revenue-sharing-favours-big-budget-games-and-indie-devs-arent-happy), [Fortune](https://fortune.com/2018/12/01/steam-valve-developer-revenue-agreement/)). **Unverified** against the agreement. Tax withholding applies on top ([Steam Direct](https://partner.steamgames.com/steamdirect)). Plan with a 30% cut.

### "Coming soon", demo, playtest

| Item | What it needs | Source |
|---|---|---|
| "Coming soon" page | The store presence checklist complete and reviewed. At least 5 tags, the four required capsules, at least 5 screenshots. Permissions "Publish app changes" and "Manage pricing and discounts". Public for at least two weeks before release. | [Releasing](https://partner.steamgames.com/doc/store/releasing), [Tags](https://partner.steamgames.com/doc/store/tags), [Assets](https://partner.steamgames.com/doc/store/assets/standard) |
| Demo | A separate app ID, linked to the full game. Its own depots, build and review. Optional own store page, which then needs a trailer and at least 5 demo screenshots. One wishlist notification within two weeks of the first playable release. Valve recommends no achievements in the demo. Shared cloud saves work only after the full game is released. | [Demos](https://partner.steamgames.com/doc/store/application/demos) |
| Playtest | A child app of the game, free for everyone, no charge for access. No own store page. Players sign up on the main page; Steam picks them at random from the signups in batches. Review checks only the capsule images and icons. Needs depots and a build. | [Playtest](https://partner.steamgames.com/doc/features/playtest) |

Reading: a Playtest is the cheapest first public test on Steam, but it needs the $100 fee and a main store page first. The web build is a free public test without Steam (section 7).

## 2. Technical requirements

### Must a build call Steamworks?

No. [Steamworks API overview](https://partner.steamgames.com/doc/sdk/api): integrating the API is optional, though "highly recommended". If a game uses it, `SteamAPI_Init` must succeed before any interface is used. `SteamAPI_RestartAppIfNecessary` is optional and, if called, comes first. A `steam_appid.txt` next to the executable makes it return false, which allows testing outside Steam; it must not be shipped. The SDK page says everything in the SDK beyond upload tools "is optional" ([SDK](https://partner.steamgames.com/doc/sdk)). So a first Steam release may ship the plain native build with no Steam code, and Steam Cloud can still work through Auto-Cloud (section 4).

### Depots and branches

- A depot holds files. It can be limited by OS, architecture and language. Platform-specific files go into a depot for one OS, common files into a depot for all OSes ([Depots](https://partner.steamgames.com/doc/store/application/depots)).
- If a package for an OS has no depot for it, owners cannot download, and the store page shows a warning (same page).
- Plan: three depots (Windows, Linux, macOS) plus one shared depot for assets, if assets are separate files. Builds go to a password-protected beta branch for testing. At release the depots are added to all public packages, the OS boxes are checked, and the build moves to the `default` branch ([Platforms](https://partner.steamgames.com/doc/store/application/platforms)).
- The Steam page I read does not describe the branch commands in detail; the upload tool and build scripts are in the SDK, which I did not download. **Unverified**: upload tool usage.

### Operating systems

| OS | What Valve says | What follows for us |
|---|---|---|
| Windows | Windows 7 and above is officially supported ([Platforms](https://partner.steamgames.com/doc/store/application/platforms)). Rust's tier 1 MSVC target needs Windows 10 or Server 2016 ([Rust platform support](https://doc.rust-lang.org/rustc/platform-support.html)). | Set the store minimum to Windows 10. |
| Windows, C runtime | Rust links the C runtime dynamically on MSVC by default. `-C target-feature=+crt-static` links it statically ([Rust reference, linkage](https://doc.rust-lang.org/reference/linkage.html)). The page does not say which DLLs a default build needs. | Build with `+crt-static` so no Visual C++ redistributable is needed. Check with `dumpbin /dependents`. Steam also offers common redistributables ([SDK index](https://partner.steamgames.com/doc/sdk)); I did not read that page. |
| Windows, code signing | Valve's pages that I read do not require signing. Forum reports say Steam writes files without the "mark of the web", so SmartScreen does not check them, but one Factorio thread reports Windows 11 Smart App Control blocking a Steam game ([search summary](https://forums.factorio.com/viewtopic.php?p=674556)). | **Unverified.** Not required by Valve. A certificate costs hundreds of dollars a year (also a search summary). Decide after tests on Windows 11. |
| macOS | "New macOS apps must be 64-bit and notarized"; set "App Bundles Are Notarized" in Steamworks. For macOS 10.15 and later add the entitlements `disable-library-validation` and `allow-dyld-environment-variables`. Steam is not compatible with the app sandbox ([Platforms](https://partner.steamgames.com/doc/store/application/platforms)). | Needs an Apple Developer account and a Mac for signing and notarising. Cost of the account: **unverified**, not researched. The page lists only Intel Macs (OS X 10.11 and later) as supported; it says nothing about Apple Silicon. Rust's tier 1 Apple target is `aarch64-apple-darwin` (macOS 11+). `x86_64-apple-darwin` is tier 2 (macOS 10.12+) ([Rust platform support](https://doc.rust-lang.org/rustc/platform-support.html)). Ship a universal binary or two builds. **Unverified** whether Steam wants one. |
| Linux | Steam officially supports Ubuntu 12.04 LTS or newer and SteamOS. 64-bit binaries are recommended. Native games choose a Steam Linux Runtime per branch ([Linux page](https://partner.steamgames.com/doc/store/application/platforms/linux)). | Test on the latest Ubuntu LTS, as the page recommends. |

### Which Linux runtime

- The Steam Linux Runtime gives native games a container with fixed libraries. The Steamworks page says to match the runtime to the SDK used for compiling, and lists SDL, OpenAL, FreeType and Fontconfig as inside it ([Linux page](https://partner.steamgames.com/doc/store/application/platforms/linux)).
- Valve's runtime documentation, as search snippets show, says "sniper" (Steam Linux Runtime 3.0) is the recommended runtime for new native games, and "scout" (1.0) stays the default for old ones ([container-runtime.md](https://gitlab.steamos.cloud/steamrt/steam-runtime-tools/-/blob/4d7d964d7143c185276be5a8e7bbeff5eea77bc8/docs/container-runtime.md)). I could not open the page (HTTP 403 for my fetcher). **Unverified.**
- A Steam Linux Runtime 4.0 on Debian 13.2 exists since November 2025, with SDL 3 and mostly 64-bit libraries ([GamingOnLinux](https://www.gamingonlinux.com/2025/11/valve-put-up-a-new-steam-linux-runtime-4-0-with-a-move-towards-64-bit/)). Whether 3.0 remains supported is only a commenter's claim. **Unverified.** Open question: which one to target on the release date.
- Statically linked? A default Rust Linux build links glibc dynamically. A musl build links statically ([Rust reference](https://doc.rust-lang.org/reference/linkage.html)). My own reasoning, **unverified**: a fully static musl binary cannot load the system Vulkan driver at run time, which wgpu needs, so it does not work for us. Build the glibc binary on the oldest glibc we want to support (the sniper SDK, or an old Debian container). Rust's own floor is glibc 2.17 ([Rust platform support](https://doc.rust-lang.org/rustc/platform-support.html)), but our dependencies may need more. Test inside the runtime container.

### Proton or native Linux

[Proton](https://partner.steamgames.com/doc/steamdeck/proton) says "most games work out of the box", and its advice is aimed at Windows builds. Valve gives no preference for native over Proton in the pages I read. My recommendation: ship Windows plus a native Linux build, because we already build natively on Linux, and keep Proton as the fallback to test (a Windows build on a Deck costs one test day). The wgpu Vulkan backend on Proton goes through DXVK or VKD3D. **Unverified**, not researched.

## 3. Rust and Steamworks

### Crates

| Crate | Version | Updated | Licence | Notes |
|---|---|---|---|---|
| [`steamworks`](https://crates.io/crates/steamworks) | 0.13.1 | 2026-05-05 | MIT or Apache-2.0 | Main binding, 497,360 downloads. Repository [Noxime/steamworks-rs](https://github.com/Noxime/steamworks-rs), 502 stars, 41 open issues. Crate 0.13.0 uses SDK 1.64; master uses 1.65. Features `serde` and `image` only. |
| [`steamworks-sys`](https://crates.io/crates/steamworks-sys) | 0.13.0 | 2026-04-14 | MIT or Apache-2.0 | Raw bindings, same repository. |

Coverage by `steamworks` ([docs.rs](https://docs.rs/steamworks/latest/steamworks/)):

| Feature | Types in the crate | Reading |
|---|---|---|
| Achievements and stats | `UserStats` and callbacks | Covered. |
| Cloud API | `RemoteStorage`, `SteamFile`, reader and writer | Covered. |
| Workshop | `UGC`, `QueryHandle`, `UpdateHandle`, `PublishedFileId` | Covered. |
| Input | `Input`, `InputType` | Present. Depth not checked. **Unverified.** |
| Overlay | `Friends`, `GameOverlayActivated`, `OverlayToStoreFlag` | Calls to open overlay pages. The overlay itself comes from Steam, not from the crate. |
| Leaderboards | `Leaderboard`, `LeaderboardEntry`, `UploadScoreMethod` | Covered. |
| Rich presence | Only `GameRichPresenceJoinRequested` on the page | **Unverified** whether `set_rich_presence` exists; check in the source before relying on it. |

I found no maintained alternative binding in my searches. I did not search crates.io for others in depth. **Unverified.**

I did not find the date of the last commit on the repository page. The crate was released in May 2026, seven months before the research date.

### The redistributable library and an open repository

- The SDK Access Agreement allows two things: copying the SDK in source form "solely to develop the Licensee Software", and distributing the `redistributable_bin` folder in object code, "along with the Licensee Software" ([SDK Access Agreement](https://partner.steamgames.com/documentation/sdk_access_agreement), §1.1). It does not mention public repositories. The licence is "nontransferable".
- So committing `steam_api64.dll` or the SDK headers to a public repository is not clearly allowed. **Open legal question for the lawyer.** `steamworks-sys` has the folders `lib/steam/public/steam` and `lib/steam/redistributable_bin` in its repository ([GitHub](https://github.com/Noxime/steamworks-rs/tree/master/steamworks-sys/lib/steam)), and its README says the licence MIT or Apache-2.0 applies "except files in `steamworks-sys/lib/steam/`" ([README](https://github.com/Noxime/steamworks-rs)). That is the crate authors' choice, not Valve's permission for us.
- Safe rule for us: never commit SDK files. The release pipeline reads the SDK from a private path (`STEAM_SDK_LOCATION` is a variable of the crate's build; **unverified** here, the README only mentions `DEP_STEAM_API_LIB_DIR`) and copies `redistributable_bin` into the Steam depot only.
- Our own licence: Valve says copyleft licences are generally problematic with the SDK, and permissive ones (MIT, BSD, Apache 2.0) are generally fine ([Open source on Steam](https://partner.steamgames.com/doc/sdk/uploading/distributing_opensource)). Our dependencies are permissive, so no conflict.

### Keeping Steam optional

My proposal, nothing checked in a project that does this (**unverified** as common practice):

1. A cargo feature `steam` on `paper-app` (or a small new crate `paper-steam`). Off by default. The web build and a plain native build never compile it.
2. A trait in `paper-app` for platform services (save, load, list, share, unlock achievement, submit score). The default implementation uses files (native) or browser storage (web). The Steam implementation lives behind the feature. The core crates stay unaware, as the [architecture decision](../architecture/README.md#a-later-release-on-steam) requires.
3. The `steamworks` crate loads `steam_api` dynamically, if the README is read right ("loads the SDK dynamically, so the redistributable libraries must be somewhere the OS can find them"); a build with the feature but without the library fails at start-up. So the program must handle a failed `Client::init()` (Steam not running) and fall back to the plain implementation.

### Overlay with wgpu, winit and egui

- Valve: the overlay supports DirectX 7 to 12, OpenGL, Metal and Vulkan, not software rasterisation. Call `SteamAPI_Init` before creating the OpenGL or D3D device. Launch through Steam or call `SteamAPI_RestartAppIfNecessary`. Browser games generally cannot use the overlay ([Overlay](https://partner.steamgames.com/doc/features/overlay)). So: initialise Steam before `winit` creates the window and before wgpu creates its instance.
- Valve's Linux overlay issue says the overlay depends on GLX and X WSI, so a Wayland-native program does not get it ([steam-for-linux #8020](https://github.com/ValveSoftware/steam-for-linux/issues/8020), from a search summary, **unverified**, status unclear). The owner uses X11. For the Steam build on Linux, consider forcing the X11 backend of winit if the overlay fails under Wayland. SteamOS on the Deck runs gamescope, and the overlay with gamescope has a known open issue ([gamescope #1418](https://github.com/ValveSoftware/gamescope/issues/1418), summary only). **Unverified.**
- I found no report that ties a Steam overlay problem to wgpu, winit or egui. That is a negative search result, not proof. The overlay needs a test on each OS; add this to the release checklist.

## 4. Features the owner named

Our design helps here: a plane is its fold program ([D6](../folding/README.md#d6-the-fold-program-is-the-only-stored-state)), a small text file. All sizes are my estimate.

| Feature | What Steam offers | Effort | What the design must keep open now |
|---|---|---|---|
| Steam Cloud | Auto-Cloud needs no code: file groups are set in Steamworks, and Steam syncs at start and exit. The API (`ISteamRemoteStorage`) needs code and gives control per file. Roots on Linux: `LinuxHome`, `LinuxXdgDataHome`; Windows: `WinAppDataLocal`, `WinAppDataRoaming`, `WinSavedGames` and others; macOS: `MacAppSupport` and others. Quotas (bytes and files per user) are set in Steamworks ([Cloud](https://partner.steamgames.com/doc/features/cloud)). | Small with Auto-Cloud | Keep all saves in one folder from the platform's standard data directory (`dirs`-style), as plain files with a stable name pattern such as `*.ron`, in a subfolder per kind. No absolute paths inside the files. Auto-Cloud conflicts: Steam lets the player choose; saves must tolerate being replaced from outside. |
| Workshop | Setup: an upload path in the game or a tool, an integration type (ready-to-use or curated), a header image, a short description, documentation. At least one item must exist before launch to appear in the front list. The page says to guard against malicious content and to think about an approval system ([Workshop](https://partner.steamgames.com/doc/features/workshop)). Users with temporary licences (Family Sharing, free weekend) cannot upload. The page does not describe a legal agreement for users or Valve's moderation duties; **unverified**: what the developer must moderate. | Medium | A fold program is data, not code, which limits the risk. Parsing must be safe: size limit, fold count limit, no panics on bad files (the project rule "no panics for bad files" already covers this). A "share" operation takes a plane and returns a handle; a "list" and "load" operation take handles. Keep a title, an author name and a thumbnail in the plane file or beside it. |
| Achievements and stats | Defined in the Steamworks app admin. Client calls `SetAchievement` then `StoreStats`. Stats are int, float or average rate. By default a client sets them; a game server can set them only when the stat is set to "GS". Up to 100 achievements by default. Names and icons must suit all ages ([Achievements](https://partner.steamgames.com/doc/features/achievements)). | Small | Emit game events (flight ended with distance, time, outcome class) from `paper-app` to a platform trait. Achievements are derived from those events in one place, not scattered. |
| Leaderboards | Created in the admin or by API. Sort ascending or descending. One entry per player per board, an int32 score plus up to 64 int32 of data. Writes can be set to "Trusted", then clients cannot set scores, and only the web API can. A leaderboard entry can carry an attachment such as a replay or ghost ([Leaderboards](https://partner.steamgames.com/doc/features/leaderboards)). | Medium | The page describes no anti-cheat except "Trusted" writes. The simulation runs on the player's machine, so a score can be forged. Options, my reasoning: (a) accept it and call the board "for fun"; (b) attach the fold program and throw parameters, and let a server re-run the simulation to check (works only because our simulation is deterministic and has no randomness without a seed, a rule in `CLAUDE.md`; needs a server, so large); (c) a separate board for a fixed preset and fixed throw, which anyone can verify by watching the replay. Keep the simulation deterministic and versioned now, and write the throw (plane, position, speed, angle, wind seed) as a small struct that can be stored and replayed. Scores as integers (millimetres, milliseconds). |
| Rich presence | `SetRichPresence` with the key `steam_display` and a localisation token file. One line, truncated if long ([Rich presence](https://partner.steamgames.com/doc/features/enhancedrichpresence)). | Small | Expose the current state ("folding", "flying", "hall") from `paper-app`. Needs strings per language, so keep text in one place. |

## 5. Steam Deck

### Ratings

[Compatibility review](https://partner.steamgames.com/doc/steamdeck/compat) (page for Deck and Steam Machine):

| Badge | Requirement |
|---|---|
| Verified | The game supports the Deck's physical controls. The default controller configuration gives access to all content, with no need to change in-game settings. The default configuration reaches a playable frame rate (30 fps at 800p on the Deck). The smallest on-screen font character is never below 9 pixels high at 1280 by 800, and text is readable at 30 cm; 12 pixels is recommended. The game runs at a resolution the Deck supports; 1280 by 800 is recommended. A launcher must meet the same rules; Valve strongly advises against one. On-screen keyboard for text entry ([Recommendations](https://partner.steamgames.com/doc/steamdeck/recommendations)). |
| Playable | Works, but needs manual work: choosing a community configuration, opening the on-screen keyboard, using the touchscreen. Most failures of Verified criteria give this badge. |
| Unsupported | Does not work, for example because of unsupported anti-cheat or middleware. |

The Steamworks pages do not say how long the review takes. **Unverified.**

### Our interface on the Deck

- The Deck has a touchscreen; my reading of "using the touchscreen to navigate a launcher" as a Playable case shows Valve does not count touch as full support. The page I read does not say how touch maps to a pointer. **Unverified.**
- Plain gamepad support without any Steam code is allowed. "It's perfectly acceptable to ship conventional gamepad input as well as Steam Input" ([Getting started for developers](https://partner.steamgames.com/doc/features/steam_controller/getting_started_for_devs)). Steam presents the Deck controls as an Xbox controller to programs that use XInput, DirectInput or SDL ([Gamepad emulation best practices](https://partner.steamgames.com/doc/features/steam_controller/steam_input_gamepad_emulation_bestpractices)). Native Steam Input is only needed for gyro with mouse emulation, glyphs that stay current, and extra controller detection.
- Valve's default recommendation is to give a controller configuration that maps buttons to mouse and keyboard when the game has no controller support ([Recommendations](https://partner.steamgames.com/doc/steamdeck/recommendations)). That gives Playable at best, because a pointer-driven fold interface needs a cursor on a touchpad.
- For Verified, our egui interface needs a real focus-based navigation: every action reachable by direction buttons, an accept button and a back button, a visible focus, and a cursor-free fold gesture (select point, select target, confirm). egui has keyboard focus navigation, but I did not verify how well it works for our custom canvas. **Unverified.** The fold canvas needs its own gamepad cursor mode (a stick moves a snap-point cursor, as the point-to-point drag of the [prior art](09-prior-art.md) study suggests, with snap).
- Text: at 1280 by 800 nothing may be below 9 px; set the egui base size so that the smallest label is 12 px or more.

### Gamepad crates

| Option | State | Licence | Platforms | Web |
|---|---|---|---|---|
| [`gilrs`](https://crates.io/crates/gilrs) 0.11.2, updated 2026-05-30, 11.1 million downloads | Maintained, hosted on [GitLab](https://gitlab.com/gilrs-project/gilrs) | Apache-2.0 or MIT | Linux (evdev), Windows (Windows Gaming Input by default, XInput optional), macOS; force feedback not on macOS ([docs.rs](https://docs.rs/gilrs/latest/gilrs/)) | Yes, with the `wasm-bindgen` feature. Events come only when `next_event()` is called. |
| Steam Input through `steamworks` (`Input`) | Present in the crate | Crate MIT or Apache-2.0 | Only where Steam runs | No |

Recommendation: use `gilrs` for the first Deck pass, because it works in the browser, on all three desktop systems, and Steam passes the Deck controls through as an Xbox pad. Add the Steam Input API only if glyphs or gyro are wanted. Whether `gilrs` mappings work for the Deck's built-in controls under Steam's emulation: **unverified**; the `gilrs` page does not name the Deck. SDL's gamepad database is its main mapping source.

## 6. Sound

The program has none. The options that also work in the browser:

| Option | State (2026-12-09) | Licence | WebAssembly | Notes |
|---|---|---|---|---|
| [`kira`](https://crates.io/crates/kira) 0.12.6 | Updated 2026-10-28, 1.29 million downloads | MIT or Apache-2.0 | Per its [README](https://github.com/tesselode/kira): works "with limitations"; "static sounds cannot be loaded from files" and streaming sounds are unsupported because they use threads. | Built for games: mixer, tweens, clocks, spatial sound. Default backend `cpal`. Load sounds from bytes embedded in the binary instead of files. Whether the README is current for 0.12.6: **unverified**. Whether it runs in a browser tab I did not test. |
| [`rodio`](https://crates.io/crates/rodio) 0.23.0 | Updated 2026-10-11, 15.6 million downloads. Its README warns that the core audio engine is being rewritten. | MIT or Apache-2.0 | The pages I read say nothing; it plays through `cpal`, which has a browser backend. **Unverified.** | Simple play-a-sound API, a mixer. |
| [`cpal`](https://crates.io/crates/cpal) 0.18.2 | Updated 2026-08-16, 33.3 million downloads | Apache-2.0 | Web Audio API backend with the `wasm-bindgen` feature. An AudioWorklet backend for lower latency needs nightly Rust, atomics and cross-origin isolation headers ([README](https://github.com/RustAudio/cpal)). | Low level; we would write our own mixer. |
| [`oddio`](https://crates.io/crates/oddio) 0.7.4 | Last release 2023-10-15, 65,764 downloads | MIT or Apache-2.0 | Not documented in what I read. | Stale. |
| Web Audio API directly (through `web-sys`) | Browser standard | Not applicable | Web only | Needs a second implementation for native; two code paths. |

Latency, from the [cpal README](https://github.com/RustAudio/cpal): smaller buffers reduce latency and raise the risk of glitches; ALSA default buffers can be very deep; the AudioWorklet backend aims at lower latency than the default web backend. No crate gives a measured figure in the pages I read. Our sounds (wind, paper rustle, a thud on landing, UI clicks) do not need low latency, so this does not decide.

Recommendation: `kira`, loading embedded sound data. Reasons: it has what a game needs (mixing, volume tweens, a bus for music and effects, spatial sound for the flight), it is maintained (release a month before the research date), and it sits on `cpal`, so native and Web Audio use one code path. Risk: the web limits above. Spike first: build a 20-line `kira` example to `wasm32-unknown-unknown`, play an embedded sound after a click, and see whether it runs. If it fails, fall back to `rodio` or `cpal` plus a small mixer of our own. Browsers also block sound until the first click, which is a rule of the web, not of the crates; the web build needs a "click to start" step. The file formats are a size question: Ogg Vorbis is small; the `symphonia` decoder in `kira` adds binary size. **Unverified**: size.

## 7. A web build next to a Steam build

- The Steam Distribution Agreement, which would answer this, is shown only at sign-up. I could not read it. I found no public text.
- What the public pages say:
  - Steam keys: they "shouldn't give buyers a better deal than Steam customers get". Temporary discounts elsewhere are allowed when Steam customers get a comparable deal soon ([Steam Keys](https://partner.steamgames.com/doc/features/keys)). Keys are for games, demos and DLC sold on Steam. The page does not address a free web version.
  - Early Access: the price must be no higher than on any other service, and the game must not come later to Steam than elsewhere ([Early Access](https://partner.steamgames.com/doc/store/earlyaccess)).
  - A court filing summarised by [GamingOnLinux](https://www.gamingonlinux.com/2026/01/uk-lawsuit-against-valve-given-the-go-ahead-steam-owner-facing-up-to-656-million-in-damages/) says Valve's agreement has "Platform Parity Obligations" that prohibit selling on better terms elsewhere. Valve disputes the claim about their effects, not their existence, in that summary. **Unverified** wording.
- Reading: price parity is about price, not about a free offer. A free browser version with fewer features next to a paid Steam version is probably allowed, but I have no primary proof. **Question for the lawyer and for Steamworks support**, answered before the web build is promoted as "the full game, free".
- Steam's pricing page ([Pricing](https://partner.steamgames.com/doc/store/pricing)) lists a minimum price (the $0.99 tier), says paywalls that block play until payment are unsupported, and says switching from free to paid needs a week's notice through a News Event. If the Steam game is free to play, the demo rules and the free-to-play rules differ; I did not read the free-to-play page.
- What others do, from the store pages I read:
  - Paper Sky: a playable demo on Steam, the full game still "coming soon" ([store page](https://store.steampowered.com/app/1617230/Paper_Sky)).
  - Paper Planes Lab and whatifs.fun are free web simulators, and I found no paid edition of either ([prior art](09-prior-art.md)).
  - A pattern of "free web demo, paid full version" in other games: I did not verify any example. **Unverified.**
- Design consequence: define what the web build lacks (cloud saves, workshop, achievements) so it is a "lite" version by construction, not by a paywall.

## 8. Legal points for a lawyer

Questions only, no answers.

| Topic | Question |
|---|---|
| Named plane designs | Does a commercial product need permission to use the names "Suzanne" (John Collins) and "Sky King" (Takuo Toda)? Are fold instructions for a given design protected, or only the diagrams and texts? Does the fold program, our own notation, count as a copy? Should the names be removed, or replaced by neutral ones with credit in a credits page? See the [architecture note](../architecture/README.md#a-later-release-on-steam). |
| Trademarks | Is "Paper Planes", "Paperplane" or "Paper Airplane" free to use as a product name on Steam? (Not researched; a trademark search is part of the question.) |
| Fonts | B612 is under the SIL Open Font License v1.1, copyright 2012 Airbus ([repository](https://github.com/polarsys/b612)); the README also lists Eclipse licences. Does the OFL allow bundling it in a paid game and in the web build? What notice must the credits show? Is a reserved font name declared (I could not see)? |
| Dependencies | Does `cargo deny` with permissive-only licences (all 399 packages as of 2026-12-09) cover the duty to ship notices (MIT, BSD, Apache 2.0 need the copyright text)? Does the tool `cargo about` or similar produce an acceptable credits page? The two crates with a copyleft choice (`self_cell`, `r-efi`): is it enough to document the permissive choice? |
| Steamworks SDK | May `steam_api` files or the SDK headers sit in our public repository (section 3)? Does the open-source code of this program and the "Licensee Software" definition fit together? |
| Age ratings | Valve's content survey produces regional ratings ([Content survey](https://partner.steamgames.com/doc/gettingstarted/contentsurvey)). In Germany a game without a valid age rating is hidden from customers ([Germany](https://partner.steamgames.com/doc/gettingstarted/contentsurvey/germany)). Which answers are right for a game with no violence and no user chat, and who is responsible for the answers, the owner as a person or a company? Workshop sharing: does user-made content change the survey? |
| Privacy | Which data does the program collect: none today. With Steam: Steam IDs, leaderboard entries, workshop items with author names. Is a privacy statement needed on the store page (Valve's pages I read do not say), and for the web build? Does a crash report (the architecture lists it as "open for later") change that? |
| EU seller rules | Does the owner count as a "trader" under the Digital Services Act, and will the store show name, address, phone and email? Other stores state this duty ([Epic](https://legal.epicgames.com/epicgames/marketplace-disclosure-requirements), [Apple](https://developer.apple.com/help/app-store-connect/manage-compliance-information/manage-eu-digital-services-act-compliance-information)); I found no Valve page on it. **Unverified** for Steam. Does a home address become public, and is a business address or a company the better way? |
| Business form | Sole proprietor or company? Tax treatment of foreign income (W-8BEN treaty claims, withholding), VAT or income tax at home, and commercial registration. |
| Sharing content | What are the owner's duties for content that players upload to a workshop (notice and takedown, terms for uploaders)? The Workshop page I read names no legal agreement. |
| Generative AI | The content survey asks for AI use in development and in the product ([Content survey](https://partner.steamgames.com/doc/gettingstarted/contentsurvey)). What counts here for code written with AI help? |

## 9. Store presence basics

Required assets, from [Store assets](https://partner.steamgames.com/doc/store/assets/standard):

| Asset | Size (pixels) | Required |
|---|---|---|
| Header capsule | 920 by 430 | Yes |
| Small capsule | 462 by 174 | Yes |
| Main capsule | 1232 by 706 | Yes |
| Vertical capsule | 748 by 896 | Yes |
| Page background | 1438 by 810 | Optional |
| Screenshots | At least 1920 by 1080, 16:9, at least 5, real gameplay, at least four suitable for all ages | Yes |
| Trailer | .mov, .wmv or .mp4, H.264 and AAC preferred, up to 1920 by 1080, 30 or 60 fps, at least 5,000 kbps, 16:9 preferred ([Trailers](https://partner.steamgames.com/doc/store/trailer)). The page names no length. | Not required for a normal game page I read; **unverified**. A demo page needs one. |

Capsule text: only the game title. The logo must be legible at 120 by 45.

Tags: at least 5 before launch, up to 20 count, the first five weigh most; players add tags too ([Tags](https://partner.steamgames.com/doc/store/tags)). Candidates from comparable pages: Simulation, Physics, Flight, Sandbox, Casual, Relaxing, Singleplayer, Stylized. Paper Sky and Fold & Fly use "Flight", "Relaxing", "Casual".

Prices of similar small games (store pages I read on 2026-12-09):

| Game | Price | Note |
|---|---|---|
| [Fold & Fly](https://store.steampowered.com/app/3812280/Fold__Fly) | €3.99 | July 2025, 86% positive of 15 reviews |
| [Paper Planes](https://store.steampowered.com/app/2301500) | €9.75 | Early access since January 2025, last update over 21 months ago |
| [Paper Sky](https://store.steampowered.com/app/1617230/Paper_Sky) | No price yet | Coming soon, with demo |

Two data points are too few for a rule. Valve's price floor is the $0.99 tier. **Unverified**: where a fold-and-fly simulator fits; a price in the range of the first two rows is a starting guess, not a finding.

## Proposed changes

"Before first public test" means the first public build of the web or native program, outside Steam. "Before store release" means before the Steam page goes up.

| # | Change | Target | Size | When | On `main` (2026-12-11) |
|---|---|---|---|---|---|
| 1 | Platform interface in `paper-app` with operations save, load, list, share, and an event sink for flight results. Implementations: files (native), browser storage (web), later Steam. | architecture README, `paper-app` | Medium | Before first public test (the interface); Steam part before store release | Built in part: storage backends for files and for the browser in `crates/paper-app/src/storage/` (`files.rs`, `browser.rs`); the Steam part is not built. |
| 2 | Store saves and planes in the platform's standard data folder, one folder, plain files with stable names, no absolute paths inside. | `paper-app`, architecture README | Small | Before first public test | Built: planes live in the platform data folder (`crates/paper-app/src/storage/`). |
| 3 | Keep the simulation deterministic and versioned. Write the throw as a small stored struct, so that a flight can be replayed and a score re-checked. | flight, architecture README | Small | Before first public test | Built: deterministic replay from a journal of the inputs ([D63](../architecture/logging.md#d63-one-journal-per-session-in-three-layers) to [D65](../architecture/logging.md#d65-the-journal-stays-on-the-machine-and-cleans-up-after-itself)). |
| 4 | Defensive parsing of shared plane files: size and fold-count limits, errors without panics. | `paper-fold`, folding README | Small | Before first public test (needed for share codes too) | Built: a limit on the steps of a program (`crates/paper-fold/src/program.rs`) and a read limit on plane files (`crates/paper-app/src/storage/folder.rs`). |
| 5 | Cargo feature `steam` (off by default), in `paper-app` or a new crate `paper-steam`. Never commit SDK files. Handle a failed `Client::init()` by falling back. A new crate arrow needs a decision record. | architecture README (new decision), root `Cargo.toml` | Medium | Before store release | Not built: no `steam` feature in the workspace. |
| 6 | Initialise Steam before window and wgpu instance creation; test the overlay on Windows (Direct3D 12 and Vulkan), Linux (X11 and Wayland, plus gamescope) and macOS (Metal). | `paper-app`, release checklist | Small | Before store release | Not checked on 2026-12-11. |
| 7 | Gamepad input through `gilrs` with a stick-driven snap cursor for the fold canvas and focus navigation for the whole interface. | interface docs, `paper-app` | Large | Before store release; design the cursor mode now | Not checked on 2026-12-11. |
| 8 | Test at 1280 by 800: smallest text 12 px, every action reachable with a pad, on-screen keyboard for any text field (plane name). | interface docs | Medium | Before store release | Not checked on 2026-12-11. |
| 9 | Sound through `kira` with embedded sound data; spike first for `wasm32-unknown-unknown`; "click to start" in the web build. Fallback: `rodio` or `cpal` with an own mixer. | architecture README (new decision), `paper-app` | Medium | Spike before first public test; full sound before store release | Not checked on 2026-12-11. |
| 10 | Credits page with the B612 notice and all dependency notices, generated from `Cargo.lock`. | `paper-app`, `deny.toml`, docs | Small | Before first public test of the web build, since it distributes the font | Not checked on 2026-12-11. |
| 11 | Presets record source and author; the program runs without the named ones. Ask the lawyer about names and instructions. | folding README, presets | Small (the code), external (the answer) | Before store release | Not checked on 2026-12-11. |
| 12 | Windows build with `+crt-static`; check dependencies with `dumpbin`. A decision on code signing after tests on Windows 11. | architecture README, CI | Small | Before store release | Not checked on 2026-12-11. |
| 13 | Linux release build in the Steam Linux Runtime SDK container (sniper or 4.0, to be decided); test on the Deck. | CI | Medium | Before store release | Not checked on 2026-12-11. |
| 14 | macOS: universal or two builds, notarisation, entitlements. Decide whether macOS is in the first release. | CI, architecture README | Large | Before store release, optional | Not checked on 2026-12-11. |
| 15 | Start the Steamworks paperwork (agreement, $100 fee, bank, tax, identity) once a store release is likely; it takes 15 to 30 days and gates the two-week "Coming soon" clock. | `STATUS.md` or roadmap | Small (owner's time) | Weeks before store release | Not checked on 2026-12-11. |
| 16 | Auto-Cloud for the saves folder (no code), then achievements and stats (`UserStats`), then Workshop and leaderboards after the first Steam release. | roadmap | Small, small, medium, medium | Cloud and achievements before store release; the rest later | Not checked on 2026-12-11. |
| 17 | Ask a lawyer the questions of section 8; ask Steamworks support about a free web version next to a paid Steam version. | roadmap | Small (owner's time) | Before store release | Not checked on 2026-12-11. |
| 18 | Capture store assets from the program: five 1920 by 1080 screenshots, four capsules, a trailer. Add a screenshot mode (no interface, fixed resolution) to the program. | `paper-app`, roadmap | Medium | Before store release | Not checked on 2026-12-11. |
| 19 | Use a Steam Playtest or the web build as the first public test; decide which. | roadmap | Small | Before first public test |

## Sources

Read in full or in the part relevant to the claim:

- Steamworks: [Getting started](https://partner.steamgames.com/doc/gettingstarted), [Steam Direct](https://partner.steamgames.com/steamdirect), [Onboarding](https://partner.steamgames.com/doc/gettingstarted/onboarding), [Onboarding FAQ](https://partner.steamgames.com/doc/gettingstarted/faq), [Releasing](https://partner.steamgames.com/doc/store/releasing), [Store assets](https://partner.steamgames.com/doc/store/assets/standard), [Trailers](https://partner.steamgames.com/doc/store/trailer), [Tags](https://partner.steamgames.com/doc/store/tags), [Pricing](https://partner.steamgames.com/doc/store/pricing), [Depots](https://partner.steamgames.com/doc/store/application/depots), [Platforms](https://partner.steamgames.com/doc/store/application/platforms), [Linux](https://partner.steamgames.com/doc/store/application/platforms/linux), [Demos](https://partner.steamgames.com/doc/store/application/demos), [Playtest](https://partner.steamgames.com/doc/features/playtest), [Early Access](https://partner.steamgames.com/doc/store/earlyaccess), [Steam Keys](https://partner.steamgames.com/doc/features/keys)
- Steamworks features: [API overview](https://partner.steamgames.com/doc/sdk/api), [SDK index](https://partner.steamgames.com/doc/sdk), [SDK Access Agreement](https://partner.steamgames.com/documentation/sdk_access_agreement), [Open source on Steam](https://partner.steamgames.com/doc/sdk/uploading/distributing_opensource), [Overlay](https://partner.steamgames.com/doc/features/overlay), [Cloud](https://partner.steamgames.com/doc/features/cloud), [Workshop](https://partner.steamgames.com/doc/features/workshop), [Achievements](https://partner.steamgames.com/doc/features/achievements), [Leaderboards](https://partner.steamgames.com/doc/features/leaderboards), [Rich presence](https://partner.steamgames.com/doc/features/enhancedrichpresence), [Steam Input getting started](https://partner.steamgames.com/doc/features/steam_controller/getting_started_for_devs), [Gamepad emulation](https://partner.steamgames.com/doc/features/steam_controller/steam_input_gamepad_emulation_bestpractices), [Content survey](https://partner.steamgames.com/doc/gettingstarted/contentsurvey), [Germany ratings](https://partner.steamgames.com/doc/gettingstarted/contentsurvey/germany)
- Steam Deck: [Compatibility review](https://partner.steamgames.com/doc/steamdeck/compat), [Recommendations](https://partner.steamgames.com/doc/steamdeck/recommendations), [Proton](https://partner.steamgames.com/doc/steamdeck/proton)
- Rust: [Platform support](https://doc.rust-lang.org/rustc/platform-support.html), [Linkage reference](https://doc.rust-lang.org/reference/linkage.html)
- Crates: crates.io API pages for [steamworks](https://crates.io/crates/steamworks), [steamworks-sys](https://crates.io/crates/steamworks-sys), [gilrs](https://crates.io/crates/gilrs), [kira](https://crates.io/crates/kira), [rodio](https://crates.io/crates/rodio), [cpal](https://crates.io/crates/cpal), [oddio](https://crates.io/crates/oddio); [steamworks-rs repository](https://github.com/Noxime/steamworks-rs) and [docs.rs](https://docs.rs/steamworks/latest/steamworks/); [kira repository](https://github.com/tesselode/kira); [cpal README](https://github.com/RustAudio/cpal); [rodio README](https://github.com/RustAudio/rodio); [gilrs docs](https://docs.rs/gilrs/latest/gilrs/)
- Fonts and stores: [B612](https://github.com/polarsys/b612); store pages of [Fold & Fly](https://store.steampowered.com/app/3812280/Fold__Fly), [Paper Planes](https://store.steampowered.com/app/2301500), [Paper Sky](https://store.steampowered.com/app/1617230/Paper_Sky)

Seen only in search results or summaries (treat as **unverified**):

- Revenue share tiers: [PC Gamer](https://www.pcgamer.com/uk/valves-new-revenue-sharing-favours-big-budget-games-and-indie-devs-arent-happy), [Fortune](https://fortune.com/2018/12/01/steam-valve-developer-revenue-agreement/)
- Platform parity obligations: [GamingOnLinux, January 2026](https://www.gamingonlinux.com/2026/01/uk-lawsuit-against-valve-given-the-go-ahead-steam-owner-facing-up-to-656-million-in-damages/)
- Steam Linux Runtime: [container-runtime.md](https://gitlab.steamos.cloud/steamrt/steam-runtime-tools/-/blob/4d7d964d7143c185276be5a8e7bbeff5eea77bc8/docs/container-runtime.md) (HTTP 403 for my fetcher), [Runtime 4.0 article](https://www.gamingonlinux.com/2025/11/valve-put-up-a-new-steam-linux-runtime-4-0-with-a-move-towards-64-bit/)
- Overlay on Linux and gamescope: [steam-for-linux #8020](https://github.com/ValveSoftware/steam-for-linux/issues/8020), [gamescope #1418](https://github.com/ValveSoftware/gamescope/issues/1418)
- Windows signing and SmartScreen: [Factorio thread](https://forums.factorio.com/viewtopic.php?p=674556)
- EU trader rules on other stores: [Epic](https://legal.epicgames.com/epicgames/marketplace-disclosure-requirements), [Apple](https://developer.apple.com/help/app-store-connect/manage-compliance-information/manage-eu-digital-services-act-compliance-information)
