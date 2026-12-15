# Repository setup

How this repository is laid out, how it tracks its two upstreams, and how
players end up with a working build without any game code in the repo.

## Upstreams

| Project | What it is | Pinned at | License |
|---|---|---|---|
| [fearkov/3dsrecomp](https://github.com/fearkov/3dsrecomp) | ARM11/CRO static recompiler to C | `d143f2c` (ABI 8) | MIT |
| [fearkov/zakuro](https://github.com/fearkov/zakuro) | 3DS HLE runtime, Vulkan renderer | `14e5786` (0.2.33) | MIT |

Two single-game forks of the same pair have already shipped, and each
made different choices:

| | Haiku (Fire Emblem Fates) | fe-awakening-recomp | This repo |
|---|---|---|---|
| Upstream code | copied into `vendor/`, modified, no history | upstream pinned by commit + `.patch` files | git submodules on our own forks |
| Game code built by | the player's PC, into `game.dll` | the player's PC | the player's PC |
| C compiler | w64devkit subset in the zip | Zig, downloaded on demand | Zig on demand (see below) |
| Overrides | `overrides/`, one file per subsystem | none | `overrides/`, one file per feature |

Why submodules on forks rather than either of those:

- Merging upstream stays cheap. `git merge upstream/main` in the fork,
  then fix conflicts in our few patches. Haiku's copy has lost its
  upstream base (it is one squashed commit). Patch files break whenever
  a hunk's context changes.
- Patches stay small and reviewable, one commit each, ready to offer
  upstream (`Link::external`, the `--pad` option, passing overrides to
  the in-app recompile).
- Cargo path dependencies just work, and so does
  `3dsrecomp port --zakuro <checkout>` (`docs/port.md`).

## Layout

```
Tri-Force-madness/
├─ .gitmodules
├─ Cargo.toml              # workspace; path deps into vendor/, [patch] for 3dsrecomp's git deps
├─ vendor/
│  ├─ zakuro/              # submodule → <you>/zakuro, branch tfh
│  └─ 3dsrecomp/           # submodule → <you>/3dsrecomp, branch tfh
├─ crates/
│  ├─ tfh/                 # the program players run: launcher, setup, overlay, input router
│  ├─ tfh-net/             # transport: sessions, paths, punching (from Haiku's netplay)
│  ├─ tfh-server/          # headless rendezvous and relay
│  └─ tfh-netem/           # dev only: delay, jitter and loss between instances
├─ overrides/              # C, one file per feature, plus host.c and ops.h
├─ assets/                 # our own files only: comms.toml, icons, default settings
├─ tools/                  # dev tools: inspect_dump.py now; build, run-loopback and package scripts later
├─ docs/
└─ .gitignore              # dumps, generated C, libraries, hints, runs/
```

The fork branches carry only general patches: things any game could use,
which we would offer upstream. Anything specific to Tri Force Heroes lives
in this repo, outside `vendor/`.

## Setting it up

Our copies are `Tri-Force-madness-zakuro` and `Tri-Force-madness-3dsrecomp`,
private for now. GitHub won't make a fork of a public repo private, so they
are plain empty repos with the upstream history pushed into them; merging
upstream works the same as in a fork:

```powershell
# in each copy: upstream as a remote, a tfh branch at the pinned commit
git clone https://github.com/fearkov/zakuro; cd zakuro
git remote rename origin upstream
git remote add origin https://github.com/<you>/Tri-Force-madness-zakuro
git push origin 14e5786:refs/heads/main
git switch -c tfh 14e5786; git push -u origin tfh; cd ..

git clone https://github.com/fearkov/3dsrecomp; cd 3dsrecomp
git remote rename origin upstream
git remote add origin https://github.com/<you>/Tri-Force-madness-3dsrecomp
git push origin d143f2c:refs/heads/main
git switch -c tfh d143f2c; git push -u origin tfh; cd ..
```

While they're private, CI needs a token to check them out: a fine-grained
personal access token with read access to both repos' contents, saved as
the `SUBMODULES_TOKEN` secret of this repo. Without it, the checkout falls
back to the default token, which only works once they're public.

```powershell
# this repo
git init Tri-Force-madness; cd Tri-Force-madness
git submodule add -b tfh https://github.com/<you>/Tri-Force-madness-zakuro vendor/zakuro
git submodule add -b tfh https://github.com/<you>/Tri-Force-madness-3dsrecomp vendor/3dsrecomp
```

Root `Cargo.toml`:

```toml
[workspace]
resolver = "2"
members = ["crates/*"]
exclude = ["vendor/zakuro", "vendor/3dsrecomp"]

[workspace.dependencies]
zakuro      = { path = "vendor/zakuro/crates/zakuro" }
zakuro-core = { path = "vendor/zakuro/crates/zakuro-core" }
zakuro-fs   = { path = "vendor/zakuro/crates/zakuro-fs" }
recomp3ds   = { path = "vendor/3dsrecomp" }

# zakuro pulls 3dsrecomp from git; point it at our fork's checkout
[patch."https://github.com/fearkov/3dsrecomp"]
recomp3ds  = { path = "vendor/3dsrecomp" }
recomp-abi = { path = "vendor/3dsrecomp/abi" }
```

The `[patch]` block is the one Haiku uses (its `source/Cargo.toml:50-52`),
and covers both places Zakuro pulls the recompiler from git
(`Cargo.toml:30` and `crates/zakuro/Cargo.toml:34`). Upstream's
`rust-toolchain.toml` just says `stable`. Ours pins an exact version
(for example `channel = "1.xx.0"`), so a release can be rebuilt bit for
bit later.

### Updating an upstream

```powershell
cd vendor/zakuro
git fetch upstream; git merge upstream/main   # resolve, run cargo test
git push; cd ../..
git add vendor/zakuro; git commit -m "Update zakuro to 0.2.xx"
```

Check the ABI on every 3dsrecomp update. `RECOMP_ABI` in `abi/recomp.h`
(8 at `d143f2c`) has to match what our Zakuro expects, or the library is
refused and everything runs in the interpreter (`docs/port.md`). After an
ABI bump, check every override against the new `recomp.h` (version 6, for
example, changed how overrides return: `docs/overrides.md`).

## How players get the game code

The repo and the release hold no game code or assets. Players supply a
decrypted dump (`.3ds`/`.cci`/`.cxi`) of their own cartridge or eShop copy.
The game code is recompiled on their PC:

1. Check the dump. Read the title ID and code hash from the exheader
   and code, and look them up in our table of supported builds. An
   unknown build can still run, but without overrides and with a warning
   ([pc-features.md](pc-features.md#addresses-across-regions)). An update
   or DLC installed next to the dump is picked up the way Zakuro does it
   (`zakuro/src/recompile.rs:191-266`).
2. Get a compiler. Upstream Zakuro downloads Zig 0.17.0 when no C
   compiler is found, from the Zig community mirrors with ziglang.org
   last, and checks size and SHA-256 (`zakuro/src/zig.rs:12-35`,
   `:117-148`). We keep that.
3. Recompile. `recomp3ds::build::build` with the bundled hints and the C
   in `crates/tfh/overrides/`, which the program hands to the fork's
   in-app recompile (`GameOverlay::overrides`). The fork notes them next
   to the library, so one built without them shows as outdated.
4. Run. The library loads the way Zakuro loads any recompiled game, and
   the program talks to its overrides through a mailbox in the game's
   memory ([pc-features.md](pc-features.md#calling-the-game-from-the-program)).

### Zig or w64devkit

| | Zig (download on demand) | w64devkit (bundled) |
|---|---|---|
| Download | ~100 MB the first time, needs internet | adds ~50 to 80 MB to the zip, works offline |
| Work for us | none, it's upstream | packaging, a file list, GPL source on request |
| Used by | Zakuro, fe-awakening | Haiku |
| Library build, this game | 540 s and 630 s (Zig 0.17.1) | 1,001 s (gcc 16.2.0, v2.12.1) |
| Library size | 131 MB | 127 MB |
| 3,600 headless frames | 6.64 s, 6.16 s | 6.20 s, 6.43 s |

Zig it is. Measured on the same machine with the same hints (task
1.7, [bring-up.md](bring-up.md)): the two libraries run the game at the
same speed within run-to-run noise, and Zig builds in a little over half
the time. The full w64devkit release is a 69.5 MB download that unpacks
to 763 MB. Zig's one problem so far was its first link failing to build
its MinGW runtime; the first-run setup should link a tiny DLL to warm
Zig's cache first. Switch to w64devkit only if Zig turns out unreliable
on players' machines. If we do bundle
it, copy Haiku's file list (`dev/builder/toolchain.txt`) and its GPL
source zip script (`toolchain-source.sh`).

## Keeping game data out of git

`.gitignore` covers dumps, generated C, built libraries, hints files and
test-run folders. Also:

- `hints.txt` additions are addresses only, which is how upstream ships
  them (`3dsrecomp/hints.txt` header). They contain no game code.
- Screenshots in docs and issues are fine. Extracted textures, models,
  text or audio aren't.
- Region tables (`regions/*.tsv`) are addresses and our own names.
- Never commit a save state: it contains game memory.

## Credits

Code taken from Haiku (`Link::external`, the `netplay` transport, the hook
pattern, bottom-screen modes) keeps its MIT copyright notice in the file
header and is listed in `THIRD_PARTY_NOTICES.md`, as fe-awakening-recomp
does for its upstreams.

A game library built by Zig or w64devkit carries parts of the MinGW-w64
runtime, under BSD-style licences. The Windows package ships their text
next to the library: w64devkit collects it in
`COPYING.MinGW-w64-runtime.txt`, and Zig in
`lib/libc/mingw/COPYING`.
