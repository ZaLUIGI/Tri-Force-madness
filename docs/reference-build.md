# Reference build

The dump every override, hint and measurement in this repo is written
against, until a decision says otherwise. The dump itself is never in git
(`.gitignore` covers `*.cci`).

Measured with `python tools/inspect_dump.py <dump>`, which only reads the
file and prints IDs, sizes and counts.

## The dump

| | |
|---|---|
| Region | USA (English, French, Spanish) |
| Title ID | `0004000000176F00` |
| Product code | `CTR-P-EA3E` |
| Code hash | `BE1E25319E22918C` (the FNV-1a 3dsrecomp keys hints by, from `3dsrecomp hints`) |
| Format | `.cci`, 1 GiB, decrypted (NoCrypto set on every partition) |
| Game partition | 524,320,768 bytes |
| ExeFS `.code` | 6,447,104 bytes, not compressed |
| `.text` | 5,746,208 bytes at `0x00100000` |
| RomFS | 517,619,712 bytes, 514 files |
| CRO modules | none: no `.cro`, `.crs` or `.crr` in the RomFS, and the code never names the `ldr:ro` service that loads them |
| Download Play child | partition 2, 23,896,064 bytes |
| Update | none in the dump: it's the cartridge version |
| Upstream data | none: the title ID has no section in 3dsrecomp's `hints.txt` and no row in Zakuro's `COMPATIBILITY.md` or `enhancements.txt` |

## What this settles

- No CRO modules. All of the game's code is in `code.bin`, so Zakuro's
  hints, which only cover the main executable, cover all of it. The CRO
  work in Phase 1 isn't needed ([roadmap.md](roadmap.md#cro-modules-the-known-gap)).
- Overrides use plain `RECOMP_OVERRIDE(address)`, with addresses between
  `0x00100000` and `0x0067AE20`, the end of `.text`. `RECOMP_OVERRIDE_IN`
  isn't needed.
- The game links Pia. The code contains `nn::pia::common`, a Pia `Session`
  whose `maxSilenceTime` is checked against
  `NN_PIA_SESSION_MAX_SILENCE_TIME_MIN`/`_MAX`, and the `nwm::UDS`
  service name. NEX (`nn::nex`) is linked for online play, which this
  port doesn't use. See [uds.md](uds.md#what-is-inside-the-game).
- UDS: the code holds the header words of the `…2` commands Zakuro
  implements, and none of the old ones it lacks
  ([uds.md](uds.md#command-table)).
- The Download Play child is on the cartridge, so one-copy multiplayer
  through `dlp:SRVR` is possible later
  ([uds.md](uds.md#download-play)).
- The RomFS holds `szs`, `arc`, `bch`, `bcstm`, `ctpk`, `byaml`, `ptcl`
  and `bcsar` files. None of them is code; they only matter for the
  graphics and audio checklist.

## Still open

- Cartridge version or the latest update (v3.3.0). For now the
  cartridge code is the reference, by decision on 2026-12-15. The game received free
  updates after launch, and an update replaces `code.bin`, which moves
  every address. Players on the eShop or with the update installed will
  have the updated code. Pick one before writing the first override, and
  record the updated code hash here if it is chosen. Decide early:
  hints and overrides are keyed to the code hash, so a hints loop run on
  the cartridge code has to be run again on the updated code. Online
  play will probably need every player on the same version too, which
  Phase 2 should confirm. The cartridge dump is fine for first boot and
  the interpreter baseline either way.
