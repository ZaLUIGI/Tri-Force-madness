# PC features: single screen, comms hotkeys, co-op modes

What the PC build adds on top of the game, and for each feature, whether it
needs a change to the game's code (an override) or only to the runtime.
Prefer a runtime change. Overrides depend on addresses that change with
region and update, they need reverse engineering, and in a networked game
a wrong one can desync the session, so use one only where the runtime
can't do the job.

References are to Zakuro `14e5786` and 3dsrecomp `d143f2c` unless marked
Haiku.

## Single screen

Upstream already has what this needs:

- `Screens::TopOnly` (`zakuro/src/settings.rs:48`) shows only the top
  screen, scaled to the window.
- Full screen is borderless (`zakuro/src/lib.rs:953`,
  `Fullscreen::Borderless`), and `--fullscreen` starts in it.

The window and taskbar show the running game's own icon from its SMDH,
and `Tri-Force-Madness.exe` has an original icon drawn by `tools/make_icon.py`.

## Hero colours

Each player can recolour the heroes from the pause menu's **Hero
colours** page, with a full colour picker:

- **Your hero**: the colour you wear on your own. In a team it's a wish
  for the hero the game gives you, picked by that hero's colour.
- **The team's colours, when you host**: green, blue and red for everyone
  in the room, and whether they overrule the players' wishes.

Changes show at once. The page saves to `hero-colours.txt` in the data
folder, which can also be edited by hand and is read again whenever it
changes:

```
green = #FF8800
blue = #8800FF
red =
mine = #00C0C0 red
host decides = no
```

A colour left empty keeps the game's. In a room the three colours come
from the host, the member who joined first, and the first player to wish
for a colour gets it, unless `host decides = yes`.

How it works: every outfit model in `Common/Costume` (`link.bch` and the
36 `costume_*.bch`) keeps its picture three times, `main.1` green, `main.2`
blue and `main.3` red, plus `main.0`, the look a hero has on their own.
In a team the game shows one by the hero's colour index (0 green, 1 blue,
2 red). At boot, `crates/tfh/src/bch.rs` finds those
copies in the player's own dump. The fork's `zakuro-gpu/src/recolor.rs`
marks the texels where the copies differ (tunic, cap, hair) and, as the
GPU's texture cache decodes one of them, tints those texels in the slot's
colour, keeping their shading. Nothing in the game's memory changes, so
the consoles can't fall out of step over it, and it works on both
renderers.

Each player's choice reaches the others as a room note (`ToRoom::Note`,
which the room keeps for late joiners). Every PC then works out the same
colours from the same notes (`colours::resolve`).

The page is the fork's `GameOverlay::menu`, a button in the pause menu
that the program built on Zakuro names and draws.

Not recoloured yet: the player icons in the menus (`IconPlayer_*` in `Lyt_Game.arc`), and effects
in `Player.ptcl`.

The fork changes defaults: top only, borderless, and a hotkey that shows
the bottom screen as an overlay while held and toggles it on a double tap.
Haiku has a fuller version of this to borrow: Haiku's
`zakuro/src/settings.rs:803-821` has `BottomScreen` modes (Auto, Panel,
Overlay, OnDemand, Classic), with the logic in `bottom_screen.rs`.

The game keeps rendering the bottom screen when it is hidden, so touch
input on it still works. The next section depends on that.

## Comms hotkeys

The bottom screen holds the eight communication icons. On PC they become
hotkeys, plus an optional radial menu on the right stick.

### Approach: synthetic touches (runtime only)

A hotkey sends a touch press at the icon's position on the bottom screen,
holds it for a few frames, then releases. Zakuro already takes touches
from the host (`zakuro/src/input.rs:81`, `Keyboard::touch`), and the mouse
path into it is at `zakuro/src/lib.rs:903-917`.

- No reverse engineering and no addresses. It works on every region and
  update, as long as the icons sit in the same place.
- The game handles it as a real tap, so online play needs nothing extra.
- The icon positions go in a small table (`assets/comms.toml`), measured
  once from screenshots in each screen state where icons can appear.

```toml
# bottom-screen pixel centres, 320x240
[icons]
slot1 = [40, 200]
# ...
[timing]
press_frames = 3
cooldown_frames = 10
```

Edge cases:

- The player is already touching the screen (dragging an item on the
  bottom screen). Queue the synthetic tap until the touch ends; never
  overlap the two.
- Screens where the icons aren't there (menus, cutscenes, the map).
  A tap at those coordinates could hit something else. Before tapping,
  compare a small hash of the bottom framebuffer region with the
  expected icon, and drop the tap if it doesn't match. That is cheap and
  keeps the feature away from game code.
- Holding the hotkey sends one tap. Repeats need a fresh press.

### Fallback: call the game's function (override)

If the icons move with game state in ways the table can't follow, find the
function the touch handler calls to send an emote, and call it from a
host hotkey instead. This needs:

- the address per region/update (see [Addresses across regions](#addresses-across-regions));
- a C-to-Rust bridge (see [Calling the host from C](#calling-the-host-from-c));
- testing online, since the emote probably goes out over the game's own
  sync channel.

Don't start here. Spend the effort only if the touch approach fails in
testing.

### Radial menu and bindings

- Defaults: D-pad up, right, down and left for the four most-used icons,
  and the right stick (flick, then release) for a radial menu of all
  eight. The keyboard gets 1 to 8.
- The radial menu is drawn by the overlay layer, not the game, and
  pauses nothing.
- The controls screen lists the bindings with their icon. Haiku's
  `controls.rs:284-307` (`PcAction`) is the model for adding PC actions to
  the bindings.

## Co-op modes

The request was "true 3-player co-op: 3 human players launch stages
together and share or swap control of the third Link". The game's own
rules make that ambiguous, so this section lays out the readings before
the design.

- Multiplayer in the game is already three humans. Local Play and
  online both need exactly three players, each on their own console.
  Over our netcode (see [netcode.md](netcode.md)) that works with no game
  changes.
- Doppels exist only in single-player. There, one player controls
  three Links and switches between them. The inactive ones stand still;
  nothing moves them.
- Two people can't play together, because a session needs three.

The mode worth adding is two humans plus a Doppel: two players and a
third Link that stands still, which either human can switch into the way
a single player switches. The rest of this section designs that mode, and
calls it 2+D. Confirm this reading before work starts (it is the open
question in [roadmap.md](roadmap.md#open-decisions)).

### Option A: a ghost console (recommended)

Run a third, hidden instance of the game on one player's PC, joined to the
same UDS network. To the game it is an ordinary third player, so its
lobby, stage start and sync all work unchanged. That instance is the
Doppel:

- Idle: it gets no input, so its Link stands still, as a Doppel
  does.
- Switch: a hotkey hands the player's controller to the ghost. The
  player's own Link gets no input and stands still. Their window shows
  the ghost's top screen instead of their own.
- Switch back: the same hotkey again.
- Both humans: whoever presses the hotkey takes the ghost if it's
  free. The other player's request is refused with a sound and a toast.
  A remote player's input reaches the ghost over the same `tfh-net`
  session, as a small input stream (a few bytes per frame).

This option leaves the game's code alone. The game's own sync runs three
real consoles, so there is no lobby or Doppel patch to get wrong and no
new way to desync. It needs only the loopback harness from Phase 2 and the
input routing below.

The costs are one more emulator instance on the hosting PC (CPU, and
about 300 MB of RAM), a second save profile for the ghost, and extra lag
for a remote player driving the ghost: their own input lag plus one
network hop.

What has to be built:

1. Per-instance input: `--pad <n>` (only controller `n`) and
   `--input-pipe <name>` (input from a local named pipe), patched into the
   fork's `gamepad.rs`/`lib.rs`. Upstream merges every controller into
   one state (`zakuro/src/gamepad.rs:13-45`).
2. Ghost mode: start without a window, render the top screen into
   shared memory only when someone is driving it, and mute its audio. The
   presenter (`zakuro/src/present.rs`) already separates producing frames
   from showing them.
3. An input router in the launcher that owns the controller and sends
   each frame's state to the player's own instance or to the ghost.
4. A ghost save profile. The ghost needs its own save. Copy the host's
   save and give it a different player name. Test early whether the game
   or the session refuses two saves that started from the same file
   (same internal IDs). If it does, the ghost needs a fresh save that has
   been played to the point where multiplayer unlocks, made once and kept.

Option A also covers three players on one PC (couch co-op) with no
extra design: three instances, `--pad 0/1/2`, and the three top screens
tiled in one window or spread across monitors.

### Option B: patch the game (overrides)

Patch the lobby to start with two players, and run the third Link's
Doppel switching inside multiplayer.

1. Find the ready check: the function that compares the joined count with
   three before letting the host start. An override returns "ready" at
   two.
2. Make the game create the third Link when only two consoles are
   present, as single-player does.
3. Put that Link under the sync model. Each Link's state is normally
   owned by its console and shared by the game's sync. A Link that no
   console owns has to be owned by one console (the host), and every
   switch moves input authority between consoles in the middle of the
   game's sync stream.

Step 3 is a change to the game's netcode, made without its source. Every
mistake there is a desync that only shows up in specific rooms, and the
right answer is unclear until the sync layer has been reverse
engineered. Only consider Option B if Option A fails for a reason that
can't be fixed, and treat it as a research project with its own estimate.

## Calling the host from C

Overrides compile into the game library on the player's PC (see
[setup.md](setup.md#how-players-get-the-game-code)), and that library is
loaded by the launcher. The `Host` table in `recomp.h` offers only memory,
`interpret`, `lookup` and `svc` callbacks (`abi/recomp.h:23-39`), so there
is no general way for C to call Rust.

Haiku's pattern solves this. The library exports a function pointer that
the program fills in after loading it:

```c
/* overrides/host.c */
#include "overrides.h"

typedef int (*TfhHook)(Context *ctx, uint32_t op);
RECOMP_EXPORT TfhHook tfh_hook = 0;
RECOMP_EXPORT const uint32_t tfh_hook_abi = 1;

/* lets the host take the call; otherwise the game's own function runs */
#define TFH_HOOK(op, address) do { \
    if (tfh_hook && tfh_hook(ctx, (op))) RETURN_TO(ctx->r[14]); \
    CALL(RECOMP_ORIGINAL(address)); \
} while (0)
```

(Haiku's version: `overrides/os_fs.c:24-32`, set from `source/src/main.rs:374`.)

The Rust side looks up `tfh_hook` with the library's symbol table after
loading, checks `tfh_hook_abi`, and stores a function that switches on
`op`. Op numbers live in one shared list (`overrides/ops.h` and
`crates/tfh/src/ops.rs`), with a test that checks the two match. A host
that doesn't know an op returns 0, so the game's code runs: a mismatched
build degrades to vanilla behaviour instead of crashing.

A reserved SVC number would also work, but it would need a change in
Zakuro's kernel, and every C-to-host call would pay for an SVC. The
exported pointer needs no change to either upstream.

## Addresses across regions

Override addresses are absolute and belong to one build of `code.bin`.
- Write every override against one reference build: the region and
  update most players own, probably USA with the latest update.
- Reach other regions through tables. Haiku writes overrides against its
  US build and turns each address literal into a symbol, filled at load
  time from per-region tables (Haiku's `source/hosted_build.rs:5-19`,
  `builder/src/regions.rs`, `dev/region/{eur,jpn}/map-*.tsv`). Do the same
  once there is more than one region to support.
- Refuse unknown builds. The launcher hashes the dump's code with the
  same FNV-1a that 3dsrecomp keys hints by (`src/build.rs:226`). A build
  with no table runs without overrides and says so. It never runs
  overrides at guessed addresses.
- For a function inside a CRO, use `RECOMP_OVERRIDE_IN(Module, offset)`
  (`docs/overrides.md`, "Modules"), which stays valid wherever the module
  loads.

## Timeout constants

If the latency tests ([netcode.md](netcode.md#latency-budget)) show that
the game drops peers at internet latencies, the fix is to raise the
game's own timeouts, starting with the value the game passes as the Pia
session's `maxSilenceTime` ([uds.md](uds.md#what-is-inside-the-game)).
Pia range-checks it against its own minimum and maximum, so stay inside
those. Each timeout is a constant in the game's code or data:
find it, patch it with an override or a data patch at boot, and measure
again. Change one constant at a time, and keep a table of what changed and
why in this document.
