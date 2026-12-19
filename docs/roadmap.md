# Roadmap

Four phases, each with tasks, an exit test and the risks that could change
the plan. The detailed design is in the other documents:

- [setup.md](setup.md): repository, forks, how players get the game code
- [uds.md](uds.md): local wireless service, command table, gaps
- [netcode.md](netcode.md): transport, direct and server modes, timing
- [pc-features.md](pc-features.md): single screen, comms hotkeys, co-op,
  overrides

Sizes are S (days), M (one to two weeks) and L (several weeks), for one
engineer who knows Rust and has the dump.

## Where upstream already is

The original plan assumed most of the base had to be built. Most of it
exists:

| Planned | Upstream state (Zakuro `14e5786`, 3dsrecomp `d143f2c`) |
|---|---|
| Analyze/build pipeline | `3dsrecomp analyze` / `build` / `port`; Zakuro also recompiles from its own UI (`zakuro/src/recompile.rs`) |
| Hints loop | automatic: Zakuro writes `<lib>.hints` every minute of play (`zakuro-core/src/hints.rs`), the next build reads it (`3dsrecomp/src/build.rs:169-221`) |
| Toolchain for players | Zakuro downloads and verifies Zig 0.17.0 when no compiler is found (`zakuro/src/zig.rs`) |
| `nwm::UDS` | implemented and tested over a TCP room relay (`zakuro-core/src/services/uds.rs`, 1,165 lines) |
| Direct host | the app can host a room in-process or join one by address (`zakuro/src/lib.rs:1518-1534`) |
| UDP P2P transport, room codes, NAT mapping | done for two players in Haiku's fork (MIT): `netplay/`, 2,355 lines |
| Single screen | `TopOnly` layout, borderless full screen |
| Overrides | `RECOMP_OVERRIDE` / `RECOMP_OVERRIDE_IN`, documented |

What's left is specific to this game: make Tri Force Heroes run well,
prove local wireless carries it, grow the transport from two players to
three, add a server, and build the PC features.

## Phase 1: lock-in and single-player bring-up

Results and how to reproduce them are in [bring-up.md](bring-up.md). So far the
game boots and reaches the hub town both interpreted and on native code,
with 0.07% of instructions interpreted on the first build.

Goal: the game runs from start to the end of the first world on the
recompiled code, at full speed, on a reference PC.

| # | Task | Size |
|---|---|---|
| 1.1 | Forks, submodules, workspace, CI (`cargo build`/`test`/`clippy` on Windows; never with a dump) per [setup.md](setup.md). Done locally: workspace, submodules on a `tfh` branch, `.github/workflows/ci.yml` (all three steps pass). Our copies of both upstreams are on GitHub (private for now) and the submodules point at them. Left: the `SUBMODULES_TOKEN` secret so CI can check them out | S |
| 1.2 | Reference build. Done: cartridge dump, USA `0004000000176F00`, code hash `BE1E25319E22918C`, no CRO modules, `3dsrecomp analyze` run; the cartridge code is the reference ([reference-build.md](reference-build.md)) | S |
| 1.3 | Baseline in the interpreter. Done: boots and reaches the hub town; see [bring-up.md](bring-up.md) | S |
| 1.4 | First recompile, then the hints loop until interpreted instructions are under 0.3%. Done: 0.01% to 0.07% through town, castle, lobby and Woodlands 1; what's left are mid-block resume points hints can't remove ([bring-up.md](bring-up.md)) | M |
| 1.5 | `3dsrecomp verify` on the library. Done: 26,769 of 26,770 functions match the interpreter, plus the four host-side divisions. Left: report the one VFP mismatch at `0x004E3950` upstream | S to M |
| 1.6 | Graphics and audio checklist (below). In progress: the scenes played so far render correctly and audio keeps up on native code; later worlds, a boss, the Coliseum itself and results screens wait on play | M |
| 1.7 | Zig against w64devkit: build time and frame time on the same PC. Done: same frame time, Zig builds in about 55% of gcc's time; Zig stays the default ([setup.md](setup.md#zig-or-w64devkit)) | S |
| 1.8 | Pia. Done: `maxSilenceTime` is range-checked in `0x0047EDEC` between 1,000 and 30,000 ms ([uds.md](uds.md#what-is-inside-the-game)). The value the game passes arrives at runtime; read it in the Phase 2 trace | S |

### The hints loop

Zakuro records where it had to fall back to the interpreter while a
recompiled library was loaded, and the next build turns those addresses
into functions. The loop:

1. Build, then play a route that covers as much code as possible: the
   hub town, the dress shop, each world's first stage, the Coliseum,
   Local Play's menus (wireless off is fine), and the options and save
   screens. Doppel switching in single-player is a good stress test.
2. Rebuild. Read the interpreted share from Zakuro's report
   (`--headless <frames>` prints one, `zakuro/src/report.rs`).
3. Repeat until a full route adds no new hints. Then send our section of
   `hints.txt` upstream (`3dsrecomp hints <rom>` prints it).
   fe-awakening carries its section as a patch to `hints.txt`.

### CRO modules: the known gap

Hints are recorded only inside the main
executable's code (`hints.rs`, the `text` range) and keyed by its code
hash, so code inside CROs that static analysis missed is never hinted.
This game has no CRO modules ([reference-build.md](reference-build.md)),
so the gap doesn't affect it and 1.4 stays M. For a game that does, the
fix would be module hints upstream: record `(module name, offset)` the way
`RECOMP_OVERRIDE_IN` names them, and have `build` read them.

### Graphics and audio checklist

For each scene: renders correctly (compare with a capture from hardware),
frame time, and audio (music, effects, voices).

- Title, file select, hub town, dress shop, a stage in each world, a boss,
  the Coliseum, the Local Play lobby, results screens.
- Effects that emulators often get wrong: water, fog, transparency on
  the costumes, the bottom-screen map.
- Audio: music loops, effect timing, stereo panning.
- Timing: does the game run at the same rate as on hardware? Measure it
  against a recording.

### Exit test

- First world finished in one sitting, with no crash and no visual or
  audio problem without a ticket.
- At least 99.7% of instructions native, `verify` clean or every mismatch
  explained.
- A steady frame rate on the reference PC across the checklist scenes.
- A 2-hour run with no crash.

### Risks

- Zakuro reports no results for this game. A missing GPU feature or
  service could block the bring-up. Mitigation: 1.3 comes first, and a blocker
  goes upstream with a minimal reproduction.

### Frame times

Measured on the reference PC (RTX 4060 Laptop GPU, 3x resolution,
Vulkan) in the real window, with `RUST_LOG=info,zakuro::fps=debug`.
Every half second the log gives the mean frame and the longest one.
`--headless` doesn't give play frame times: with no presenter on the
GPU, every frame's screens are copied back to host memory, and that
copy is most of its GPU time (about 1.2 s of every 600 batches,
against 35 ms in the window).

Test windows were not minimized. Windows trims a minimized program's
memory, and the recompiled code then faults its pages back in for
several seconds, adding 20 to 50 ms frames that a player with the
window open never sees.

Once a scene is running the game holds 60 fps with room to spare:
2.4 to 3.5 ms per frame emulated in Hytopia at the Local Play sage and
in saved states from Local Play and from single-player, and under 1 ms
of GPU time. The trouble was hitches when a scene loads. Three Local
Play states (A, B, C) and one single-player state, three runs each, as
means:

| | Before | Colours keep the textures | Plus tile decoding |
|---|---|---|---|
| Load frame, Local Play A | 262 ms | 171 ms | 108 ms |
| Load frame, Local Play B | 235 ms | 190 ms | 117 ms |
| Load frame, Local Play C | 165 ms | 152 ms | 95 ms |
| Load frame, single-player | 215 ms | 156 ms | 118 ms |
| Worst frame in the next half second, Local Play A | 46.1 ms | 9.5 ms | 6.0 ms |
| Same, Local Play B | 46.1 ms | 6.5 ms | 7.3 ms |
| Same, Local Play C | 13.7 ms | 7.2 ms | 5.1 ms |
| Same, single-player | 33.7 ms | 5.5 ms | 6.9 ms |
| Half seconds after the load with a frame over 16.7 ms, A, B and single-player, all three runs together | 6, 6, 5 | 0, 0, 0 | 0, 0, 0 |

What changed, in the Zakuro fork:

- The hero colours dropped every decoded texture whenever they were
  set, which happens on the first look after each start or load and
  whenever a room's colours change. The next frame decoded and
  uploaded the whole scene again. Now only the outfit copies get new
  texels; other textures keep theirs and the GPU keeps its images.
- A texture seen for the first time was decoded a texel at a time, and
  each ETC1 texel read its block's header again. Whole tiles in memory
  order, one header per block, are 2.5 to 4 times faster (ETC1 18 to
  6 ns a texel, RGBA8 9 to 4 ns) and give the same texels.

Still open:

- Local Play C changes scene about 6 s in and needs 95 new textures
  and dozens of new pipelines. It still has one 58 to 62 ms frame
  there. In the run that caught it, the CPU waited about 50 ms on a GPU
  fence inside a display transfer, in the frames where the compiled
  pipelines were arriving; why the GPU was that far behind isn't known
  yet. Compiling the pipelines on the draw instead
  (`ZAKURO_WAIT_FOR_SHADERS=1`) is far worse, 200 ms. Pipelines taken
  from the disk cache are made on the draw too, 17 to 23 ms for 20 or
  so in one frame.

  Measured again in the real window, on a hidden desktop: the frame is
  45 to 50 ms. It starts with a 22 to 28 ms wait for room in `submit`,
  with two batches in flight, then takes 27 pipelines from the disk
  cache at 0.2 to 1 ms each with three more waits of 4 to 10 ms in
  between. In the 600 batches around it the GPU spent 146 ms capturing
  surfaces for the game to read back, against about 52 ms elsewhere, and
  152 ms drawing. Handing the cached pipelines to the compiler threads
  made it worse, 52 to 64 ms: the draws that wait for them go through
  the generic shader and put more work on the GPU. What could help is
  making a scene's pipelines before it needs them, from a list of keys
  kept on disk; translated vertex programs are part of the key, so the
  list would have to keep their fingerprints and translate again at
  start.

  Measured again with three runs each. All 57 pipelines the scene takes
  from the disk cache have translated vertex programs, so a key list on
  its own would save nothing; it needs the translations kept too. The
  wait for room was the bigger part, so the fork now lets four batches
  be in flight instead of three (`IN_FLIGHT`). The worst frame went from
  49.5 to 35 to 37 ms in Local Play C and from 52 to 55 to 41 to 43 ms
  in another Local Play state (`p-Red`). Single-player stayed under
  16 ms, and the program uses about 60 MB more for the fourth batch's
  ring. Six in flight was no better (36 to 42 ms).

  The captures weren't the cause. A display transfer copies its surface
  back and upright for the screen, about 90 of each every half second,
  and that count stays the same before, during and after the scene
  change. Their time grows because each copy first waits at a barrier
  for the draws before it, and those cost about 20 µs a draw at the
  scene change against 4 µs later. About 20 vertex programs the scene
  brings start translating at once, and until each is done its draws
  (about 1,400) are interpreted on the GPU. Playing the scene change
  twice in one run of the test harness showed the ceiling: 85 ms the
  first time, one 17 ms frame the second, with every translation and
  pipeline already made.

  So the fork keeps both on disk, beside the game's pipeline cache
  (`<title>.programs`, `raster/hardware/kept.rs`): each translation's
  GLSL and SPIR-V by its program's fingerprint, entry point and output
  map, and the key of every pipeline a draw got, a translated one by
  its program (the lowest key, when programs differing only in words
  they never run share a module, so a replayed scene adds nothing). At
  start the kept translations become modules and the kept pipelines
  are queued for the compiler threads after anything a draw asks for,
  so a scene seen before finds them made; a draw that needs one first
  makes it as before. Each entry is encoded once, when it's kept, and
  the file is put together on the thread that writes it. The file is dropped
  when the translator's source, `hardware.rs` or the crate's version
  changes; every entry has a checksum, and one that doesn't check out
  is translated again, so no damaged SPIR-V reaches the driver. A file
  cut in half kept the 33 translations that checked out and was written
  whole again. It's written on a thread of its own once the compiler
  has nothing left, and on the way out.

  Keeping the translations alone didn't help (39 to 59 ms): the scene's
  35 pipelines were then all taken from the cache in one frame, about
  20 ms. With the pipelines kept too, the worst frame in Local Play C
  was 18.2 to 27.1 ms over seven runs (35 to 37 before), with no
  pipeline made on a draw at the scene change; 27.1 ms in `p-Red` once
  its pipelines were kept (41.6 ms the run that first saw them);
  single-player under 8 ms. Replaying Local Play C kept 74 pipelines
  run after run and left the file alone. A scene seen for the first
  time is as before. The file was 9.5 MB for 65 programs, two thirds of
  it SPIR-V, and it's dropped like the pipeline cache past 64 MB. The list grows
  with every scene played, and all of it is made at each start, in the
  background; how long that takes once it holds the whole game hasn't
  been measured.
- One file read in Local Play A took 25 ms in a single frame.
- Touching all of the library's code pages on a background thread at
  load removes the minimized-window hitches. It was left out: Windows
  trims the memory again at every minimize, which a pass at load
  doesn't cover, and with the library in the file cache an open window
  doesn't have them. A first start after a reboot, with the library
  still on disk, hasn't been measured.

## Phase 2: UDS on three local instances

Goal: three instances on one PC play a full stage together over the TCP
room, and we know the game's traffic and latency limits.

| # | Task | Size |
|---|---|---|
| 2.1 | Launcher flags `--room-host`, `--room`, `--nick`; fork patch `--pad <n>` (Zakuro merges all controllers into one, `gamepad.rs:13-45`). Done: the three room flags; `--nick` also gives each instance its own console id. Left: `--pad` | S |
| 2.2 | UDS trace logging; run the trace and fill in the command set, binds, packet sizes and rates ([uds.md](uds.md#measuring-what-the-game-uses)) | S |
| 2.3 | Three-instance loopback ([netcode.md](netcode.md#loopback-harness)): lobby, stage start, clear, back to lobby. Settle the save-profile question: does the game refuse peers whose saves came from the same file? So far: Local Play's Create a team / Join a team works for three, all from copies of one save, so the game doesn't refuse those. A joiner used to find no team about half the time: Zakuro's scan returned only beacons that had arrived before it and dropped any from before the title started wireless, which this game does right before scanning. Fixed in the fork by keeping each beacon for a second. Then the third player got "connection error": the game sends to one node through the broadcast address, and Zakuro marked that data as for every node, so the third console took the host's packets for the second as its own. Fixed in the fork too; three now form a team and reach the shared lobby room. Into Deku Forest 1 and back to the lobby through the pause menu works too, once each hero stands on its own triangle of the emblem ([netcode.md](netcode.md#tested)). Next: a stage cleared | M |
| 2.4 | Fix what the trace shows: wrong results, timing, and any command the trace catches that the static scan missed (Zakuro lacks 0x04, 0x09 and 0x0E, which the code doesn't appear to use) | S to M |
| 2.5 | Failure tests: kill the room mid-stage, pause one instance for 2 s and 10 s, kill one instance. Record what the game does; count queue drops | S |
| 2.6 | Port `Link::external` from Haiku into the fork; add the build fingerprint to the room `Hello`; turn off fast-forward and save states while a UDS network is up | S |
| 2.7 | A TCP proxy in front of the room; measure the latency budget ([netcode.md](netcode.md#latency-budget)). So far: `tools/netem.py`; the Hytopia lobby forms with three heroes at up to about 240 ms one way between consoles, with stalls, and through link cuts ([netcode.md](netcode.md#tested)). Left: a whole stage | M |

### An hour in a room

Measured on one PC through a local `tfh-server`, with harness runs built
from fork `dad7ab8`, headless on the hardware renderer at 60 fps. Three
consoles formed a team from the sage's menus and walked the lobby for an
hour (230,000 frames). All three stayed in the team with no room errors
and finished in the same 3,733 seconds. The team sent 41 KB/s the whole
hour, and handles stayed at 393 to 400. Private memory rose in small
steps by 10 to 25 MB a console after the first five minutes (to 738-764
MB), which one hour can't tell apart from caches filling. Emulated time
per frame averaged 4.6 to 6.8 ms in every ten minutes. Frames over
16.7 ms came in the same minutes on all three, most of them in minutes
2 to 4, when Windows cut each console's working set from about 700 MB to
under 190 MB with 3.3 GB of memory free. The PC was shared: another set
of three test consoles ran for part of the hour, and the CPU was
sampled at 100% twice. A pair with different recompiled libraries (the
installed one and an older build of it) also formed a team, with no
message on either side: the room compares only the build string, and
the library isn't part of it. Over about 300 lobby frames their screens
differed no more than a matched pair's (0.2 to 0.5% of pixels, against
0.1 to 0.4%). Not measured: a stage, sound running dry (the harness has
no audio output) and ping (the harness doesn't log it).

### Exit test

- Ten full stages in a row with three instances, with no desync or
  disconnect.
- The trace and the latency budget are written into the docs, as numbers.
- Every failure test either handled the way hardware would, or logged
  with a ticket.

### Risks

- The latency budget may be tight. If the game drops peers above roughly
  50 ms, internet play needs timeout patches (Phase 4) or regional
  servers. This is the result that could change Phase 3 most, which is
  why it is measured here.
- Save identity: if every peer needs a distinct save, each player
  makes their own anyway, but the ghost console needs a second save
  ([pc-features.md](pc-features.md#option-a-a-ghost-console-recommended)).
- CPU: three instances need about three times the CPU. If the
  reference PC can't hold full speed on all three, use two PCs for the
  tests and record that.

## Phase 3: transport, server and overlay

Goal: three players on three different networks play together through a
code, directly where possible and through the relay where not.

| # | Task | Size |
|---|---|---|
| 3.1 | Move Haiku's `netplay/` into `crates/tfh-net`, with its MIT notice; get its tests passing on its own | S |
| 3.2 | Three consoles: a node table, one path per joiner, the host forwarding client-to-client packets ([netcode.md](netcode.md#three-consoles-instead-of-two)) | M |
| 3.3 | Links on demand from UDS calls: wireless on without a room, a host session on `CreateNetwork2`, a code prompt on `StartScan` ([uds.md](uds.md#wireless-off-until-a-room-is-joined)) | S |
| 3.4 | Direct code mode end to end: UPnP/NAT-PMP/PCP, STUN, a code that carries addresses | S (mostly Haiku's) |
| 3.5 | `tfh-server`: short codes, registration on the data socket, candidate exchange, punching, relay, limits; Dockerfile and a systemd unit. Done over the TCP star: codes, sealing, limits, a monthly budget, a status command, the systemd unit and an install script ([netcode.md](netcode.md#running-tfh-server)). Left: everything UDP | M to L |
| 3.6 | Overlay: host, join, room panel with RTT and path state, mismatch errors (starting from Haiku's `online_ui.rs`) | M |
| 3.7 | `cargo fuzz` targets for the packet header, handshake and `Wireless` decoding | S |
| 3.8 | Field matrix: home NAT, carrier-grade NAT, a phone hotspot, IPv6-only, two players on one LAN. Record direct and relayed rates | M |

### Exit test

- Three players on three networks finish a full stage with a direct code,
  and again with a server code.
- A path forced through the relay (block UDP between two peers) still
  finishes a stage.
- `tfh-server` runs for 24 hours with simulated rooms and doesn't grow in
  memory.

### Risks

- Haiku's transport assumes two peers in more places than the
  constants. Read all of `transport.rs` before estimating 3.2.
- The relay adds latency. Show the path type in the room panel, so
  players understand why one session feels worse than another.

## Phase 4: PC features and packaging

Goal: a zip that a player unpacks on a clean Windows PC, points at their
dump, and plays, online included.

| # | Task | Size |
|---|---|---|
| 4.1 | Single screen by default: top only, borderless, bottom screen as an overlay on a hotkey ([pc-features.md](pc-features.md#single-screen)) | S |
| 4.2 | Comms hotkeys as synthetic touches, with a framebuffer check, plus a radial menu ([pc-features.md](pc-features.md#comms-hotkeys)) | M |
| 4.3 | `host.c` hook bridge, added with the first override that needs it | S |
| 4.4 | Co-op: two humans plus a Doppel through a ghost console, and three players on one PC ([pc-features.md](pc-features.md#co-op-modes)) | L |
| 4.5 | Timeout patches, only if Phase 2's budget calls for them, one constant at a time | M |
| 4.6 | Fork patch: the in-app recompile passes our `overrides/` (`build::Options::overrides`, `3dsrecomp/src/build.rs:32-33`) | S |
| 4.7 | Packaging: release build in CI, a zip with the exe, assets, licences and a SHA-256 file; first-run setup (pick dump, check it, get a compiler, recompile, play). Done: `.github/workflows/release.yml` drafts a release on a `v*` tag with the zip, `SHA256SUMS.txt` and `library.txt` ([pc-features.md](pc-features.md#making-a-release)). Left: a root `LICENSE`, and the first-run setup | M |
| 4.8 | Clean-machine test on Windows 10 and 11 VMs with no development tools | S |
| 4.9 | Updater: checks GitHub Releases at start and from Settings, offers Update, Later or Skip, checks the zip's SHA-256 and swaps the exe in place; never touches the game or its library, and says when a new build needs a recompile. Done ([pc-features.md](pc-features.md#updates)). Left: a run against a real published release | S |

### Exit test

- On a clean VM: unzip, pick a dump, and play, with no other installs.
  Record how long the first recompile takes.
- Two clean VMs and one dev PC finish an online stage.
- 2+D: two players finish a stage, each switching into the Doppel at
  least once.

### Risks

- SmartScreen: an unsigned exe gets a warning on first run. Either
  get a code-signing certificate or document the warning with a
  screenshot.
- Antivirus: a program that downloads a compiler and builds a DLL can
  look suspicious to heuristics. Keep the download verified and
  documented, and submit false positives to the vendors.
- The ghost console may cost too much on low-end PCs. Measure it in 4.4 and say
  in the docs what PC it needs.

## Open decisions

1. What "3-player co-op" means: the game already runs three humans on
   three consoles. The proposal is two humans plus a Doppel through a
   ghost console, which also gives three players on one PC
   ([pc-features.md](pc-features.md#co-op-modes)). Patching the game's
   lobby and Doppel logic is kept only as a fallback. This has to be
   confirmed before 4.4.
2. Reference build: the USA cartridge code you have, or the latest
   update (task 1.2, [reference-build.md](reference-build.md#still-open)).
3. Who runs the default `tfh-server`, and where? One small VPS is
   enough to start. The address is a setting players can change.
4. Zig or w64devkit, decided by the measurement in 1.7.
5. Which fork patches go upstream: `Link::external`, `--pad`, links
   on demand in UDS, overrides in the in-app recompile.
   Upstream review takes time, but every patch it merges is one we no
   longer have to rebase.

## Upstream patches

Every change to `vendor/` is a commit on the fork's `tfh` branch, kept
small and written so it could go upstream:

| Patch | Fork | Phase |
|---|---|---|
| `Link::external` / `LinkEnd` (from Haiku) | zakuro | 2 |
| Build fingerprint in the room `Hello`, room protocol version bump | zakuro | 2 |
| `--pad <n>` | zakuro | 2 |
| No fast-forward or save states while in a UDS network | zakuro | 2 |
| Links on demand in `uds.rs` | zakuro | 3 |
| In-app recompile passes overrides | zakuro | 4 |
| Ghost mode: no window, frames to shared memory, input from a pipe | zakuro | 4 |
