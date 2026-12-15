# Phase 1 results

Single-player bring-up on the reference build
([reference-build.md](reference-build.md)), with the commands to
reproduce each result. Toolchain: Rust 1.100.1 (MSVC), Zig 0.17.1,
Zakuro `14e5786`, 3dsrecomp `d143f2c`. `<dump>` is your own decrypted
dump; nothing here needs or contains game data.

## Where it stands

- The game boots, plays through town, the castle, the multiplayer lobby
  and the first stage on recompiled code, rendering correctly.
- 0.01% to 0.07% of instructions run in the interpreter, under the 0.3%
  target. What's left can't be removed with hints (see below).
- `3dsrecomp verify`: 26,769 of 26,770 functions match the interpreter.
- Zig stays the C compiler.

## Static analysis

```powershell
vendor\3dsrecomp\target\release\3dsrecomp.exe analyze <dump>
```

| | |
|---|---|
| Functions | 26,840 (664 Thumb) |
| Executable found as code | 92.1% |
| Literal pools | 4.3% |
| Unreached | 3.6%, the largest runs between `0x005E1464` and `0x0060649C` |
| Indirect branches | 12,060 |
| Switch tables | 295 |
| Found by | 10,553 calls, 14,118 pointers, 2,168 by scanning, 1 entry |

The largest functions are at `0x005F25E4` (5,486 instructions),
`0x005027E4` and `0x0028AECC`. The unreached runs sit together near the
end of `.text`, where tables of function pointers tend to live.

## Building and running the library

```powershell
$env:CC = "zig cc"
vendor\3dsrecomp\target\release\3dsrecomp.exe build <dump>
copy $env:APPDATA\3dsrecomp\0004000000176F00.dll build\3dsrecomp\
target\release\Tri-Force-Madness.exe <dump> --data runs\play --recompiled build\3dsrecomp
```

Keeping the library in the project's `build\3dsrecomp` (ignored by git)
and pointing `--recompiled` at it avoids depending on where `build`
installs it. Zakuro writes hints next to the library it loads.

Zig 0.17.1's first link can fail while building its own MinGW runtime
(`libmingw32.lib`, an unreadable `.d` file in its cache). Linking any tiny
file with `zig cc -shared` first builds the runtime and caches it; after
that, linking the 263 objects takes 2 s. The Phase 4 setup should do that
warm-up before the real build, since 3dsrecomp doesn't reuse compiled
objects and a failed link costs the whole compile.

## Coverage and the hints loop

| Build | Hints in | New functions from hints | Entry points | Interpreted |
|---|---|---|---|---|
| 1 | none | | 195,241 | 0.10% booting, 0.07% to the hub town |
| 2 | 1,798 | 104 | 195,319 | 0.05% on the same route |
| 3 | 5,098 | 105 | 195,320 | unchanged |
| 4 | 10,271 | 110 | 195,322 | 0.01% to 0.07% |

Builds 2 and 3 took hints from the boot, town, dress shop, castle,
Coliseum entrance and multiplayer lobby; build 4 added the first stage,
which alone brought over 5,000 new addresses but only 5 new functions.

All hinted addresses are inside `.text`. 3dsrecomp only uses a hint that
falls outside every function it knows (`apply_hints` in
`vendor/3dsrecomp/src/build.rs`), since branch targets and call returns
are labelled already. A sample of the addresses, looked up in the
generated C, sits mid-block right after a load or a store. They look like
the points where code resumes after a memory access left native code,
with the interpreter running to the next label. Hints can't remove those,
so more play mostly adds addresses, not native code. Which accesses leave
native code is a question for the Zakuro side.

The interpreted share printed at the end of a run counts from power-on
and is part of a save state, so it can't measure a run that starts from
a state.

## Verify

```powershell
cd vendor\3dsrecomp; cargo build --release --features verify; cd ..\..
vendor\3dsrecomp\target\release\3dsrecomp.exe verify <dump> build\3dsrecomp\0004000000176F00.dll 30000
```

`verify` runs each function in the library and in Zakuro's interpreter
from the same state and compares the results.

- 26,770 functions: 17,471 returned, 398 reached an SVC, 8,810 got stuck
  (waiting on something only a running game provides), 90 stopped
  otherwise.
- One mismatch: `0x004E3950`, "vfp state", a float routine (multiply,
  square root, compare). `verify` doesn't say which register or FPSCR bit
  differs. To report upstream.
- The four host-side divisions: 52,300 runs, no mismatch.

## Zig against w64devkit

Same dump, same hints, same PC; w64devkit v2.12.1 (gcc 16.2.0) on `PATH`
with `CC=gcc`:

```powershell
target\release\Tri-Force-Madness.exe <dump> --headless 3600 --mute --data runs\bench --recompiled <library folder>
```

| | Zig 0.17.1 | gcc 16.2.0 |
|---|---|---|
| Compile step | 540 s, 630 s (two builds) | 1,001 s |
| Library | 131 MB | 127 MB |
| 3,600 frames, two runs each, alternating | 6.64 s, 6.16 s | 6.20 s, 6.43 s |

The frame times overlap, so the difference is noise. Zig builds in a
little over half the time and stays the default.

## Interpreter baseline

```powershell
target\release\Tri-Force-Madness.exe <dump> --headless 1800 --interpreter --mute --data runs\interp
```

1,800 frames in 7.3 s at 1,104 MIPS (native: 1,767 MIPS, and three times
the draws in the same frames, so the interpreter couldn't hold the game's
frame rate). 10 guest threads, no CRO modules. Services used through
gameplay: `APT:A`, `boss:U`, `cfg:u`, `dsp::DSP`, `fs:USER`, `gsp::Gpu`,
`hid:USER`, `ndm:u`. Audio takes Zakuro's HLE DSP path.

## Scripting with Zakuro's `boot` harness

`zakuro-core/examples/boot.rs` runs a game headless with scripted input
and saves both screens at chosen frames (`tools/ppm_to_png.py` converts
them). Useful for reproducible coverage runs:

- `ZAKURO_SAVE_AT=frame:file` and `ZAKURO_LOAD=file` chain short runs, so
  a route can be built a segment at a time.
- `ZAKURO_INPUT` holds each entry for 6 frames; walking is a chain of
  entries 6 frames apart, and a press followed by 30 idle frames
  registers once.
- `ZAKURO_MASH_BUTTONS` ignores its value: it cycles through every button
  and taps across the bottom screen. Until `ZAKURO_MASH_UNTIL` it
  overrides `ZAKURO_INPUT`, so walking and mashing need separate runs.
- In this game, list menus take the D-pad; grid menus follow the circle
  pad. A single-player stage starts after talking to the Doppel Master,
  who wakes the dolls.

## Open

- `ndm:u` command 0x0017 is unhandled. Nothing visible breaks; look again
  in the Phase 2 trace.
- The graphics and audio checklist (roadmap 1.6) for later worlds, a
  boss, a Coliseum match and results screens.
- The `verify` mismatch above, to report upstream.
