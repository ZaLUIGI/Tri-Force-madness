# Tri-Force-Madness

A native PC port of *The Legend of Zelda: Tri Force Heroes* (Nintendo 3DS),
built from your own copy of the game, with multiplayer you can host
yourself and PC controls.

It is built on two open-source projects: [3dsrecomp], which turns the
game's ARM code into C, and [Zakuro], which runs it, providing the 3DS
operating system, services, graphics and sound. This repository holds
only the parts specific to this game and the network code. It contains no
game code or assets.

Status: Phase 1. The game boots and reaches gameplay on recompiled code. See [docs/roadmap.md](docs/roadmap.md) and [docs/bring-up.md](docs/bring-up.md).

## What it does (planned)

- Runs the game recompiled to native code, from a decrypted dump you made
  of a cartridge or eShop copy you own.
- Plays the game's own Local Play over the internet. The game still sees
  local wireless; the PCs underneath connect directly, or through a small
  server you can run yourself.
- Single-screen play: the top screen fills the window, and the bottom
  screen's communication icons are on hotkeys.
- Two players plus a shared Doppel, and three players on one PC.

## Documents

| | |
|---|---|
| [docs/roadmap.md](docs/roadmap.md) | phases, tasks, exit tests, risks, open decisions |
| [docs/setup.md](docs/setup.md) | repository layout, forks, how the game code gets built on a player's PC |
| [docs/uds.md](docs/uds.md) | the local wireless service: what exists, what the game needs, gaps |
| [docs/netcode.md](docs/netcode.md) | transport, direct and server modes, `tfh-server`, timing, security |
| [docs/pc-features.md](docs/pc-features.md) | single screen, comms hotkeys, co-op modes, overrides |
| [docs/reference-build.md](docs/reference-build.md) | the dump everything is written against, and what it settled |
| [docs/bring-up.md](docs/bring-up.md) | Phase 1 results and how to reproduce them |
| [docs/android.md](docs/android.md) | the Android test app: building it, results, limits |

`tools/inspect_dump.py <dump>` checks a dump: decrypted or not, IDs,
partitions, code modules and networking libraries. It only reads the file.

## Legal

You need your own dump of a game you own. The repository, its releases
and its issues never contain game code, game assets, dumps, generated C,
compiled game libraries or save states. Anything built from your dump is
for your own use. Don't share it.

This project isn't affiliated with or endorsed by Nintendo. *The Legend
of Zelda* and *Tri Force Heroes* are trademarks of Nintendo.

## License

MIT, see [LICENSE](LICENSE). The title font has its own, the
[SIL Open Font License](crates/tfh/assets/fonts/OFL.txt).

## Credits

- [Claude] by Anthropic helped massively with this project: research into
  the upstream code, the design docs, the bring-up runs and the code.
- [3dsrecomp] and [Zakuro] by fearkov, MIT. Our CI workflow follows
  Zakuro's.
- [Haiku], the Fire Emblem Fates port, MIT: its online transport, the
  external link and the override hook pattern are the basis for ours.
- [fe-awakening-recomp], for showing how a single-game fork packages a
  build for Windows players.
- [Zig] (MIT) and [w64devkit] by Chris Wellons (Unlicense), the C
  toolchains that build the game library. Both link the MinGW-w64 runtime,
  whose licences ship with any library they build.

[3dsrecomp]: https://github.com/fearkov/3dsrecomp
[Zakuro]: https://github.com/fearkov/zakuro
[Haiku]: https://github.com/tyle-beep/Haiku
[fe-awakening-recomp]: https://github.com/Zelkin1/fe-awakening-recomp
[Zig]: https://ziglang.org
[Claude]: https://claude.ai
[w64devkit]: https://github.com/skeeto/w64devkit
