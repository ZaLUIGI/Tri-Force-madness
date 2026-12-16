# nwm::UDS for Tri Force Heroes

How local wireless works in this port: what upstream Zakuro already does,
which commands Tri Force Heroes needs, what is missing, and how to find out
before writing code.

Line references are to the upstream commits this repo pins:

- Zakuro `14e5786` (0.2.33), `crates/zakuro-core/src/services/uds.rs`
- Zakuro `14e5786`, `crates/zakuro-core/src/room.rs`

## Starting point: upstream already implements UDS

Zakuro ships a working `nwm::UDS`. It is not a stub. The service runs on a
room, a TCP relay that every console in a session connects to
(`room.rs:1-3`). A console that is in no room reports wireless as switched
off (`uds.rs:229-233`, and `services/mod.rs:161` maps it to
`UDS_WIRELESS_OFF`), which games handle the same way as a console with
wireless disabled.

The design choices that matter for us:

- No 802.11 emulation. Consoles exchange Zakuro's own messages
  (`enum Wireless`, `uds.rs:63-100`), serialized with postcard. The
  exception is the beacon: Zakuro builds a real beacon frame
  (`uds.rs:756-809`), with Nintendo's OUI tags and the SHA-1 network-info
  hash, because games parse it themselves after `StartScan`.
- The host owns membership. `Join` → `Welcome`/`Refused` → `Peers`
  updates (`uds.rs:882-959`). Node IDs are assigned by the host: 1 is the
  host, clients get 2..max, spectators 0.
- The data path is a queue per bind. `SendTo` turns into
  `Wireless::Data`, and the receiver pushes it into each matching bind's
  queue and signals that bind's event (`uds.rs:968-987`). Each queue keeps
  256 packets and drops the oldest when full (`uds.rs:978`).
- Time is guest time. Beacons go out every 102.4 ms of *guest*
  cycles (`uds.rs:37`, `uds.rs:853-860`). `StartScan` sleeps the calling
  thread 300 ms of guest time (`uds.rs:338-340`). `ConnectNetwork2` waits
  up to 5 s of guest time for the host (`uds.rs:41`, `uds.rs:604-606`).
- There is a two-console test. `two_consoles_meet_and_talk`
  (`uds.rs:1040-1154`) covers host, scan, beacon decode, wrong passphrase,
  join, bidirectional data and leave, over an in-process `Link::pair()`.

Phase 2 therefore starts from this service: prove it carries Tri Force
Heroes with three consoles at a time, then fix what it gets wrong.

## Command table

Header words are `command_id << 16 | normal_params << 6 | translate_params`.
The ones marked *confirmed* appear verbatim in Zakuro's tests; the rest
follow the published 3DS service documentation (3dbrew) and should be
checked against what the game actually sends (see
[Measuring what the game uses](#measuring-what-the-game-uses)).

| ID | Header | Name | Zakuro | Notes |
|---|---|---|---|---|
| 0x01 | 0x00010442 | Initialize (old) | handled | same path as 0x1B |
| 0x02 | 0x00020000 | Scrap | handled | |
| 0x03 | 0x00030000 | Finalize | handled | |
| 0x04 | 0x00040402 | CreateNetwork (old) | missing | falls to `_ => return false` (`uds.rs:476`) |
| 0x05 | 0x00050040 | EjectClient | handled | |
| 0x06 | 0x00060000 | EjectSpectator | acked, no-op | |
| 0x07 | 0x00070080 | UpdateNetworkAttribute | handled | edits attribute bits in the stored network |
| 0x08 | 0x00080000 | DestroyNetwork | handled | |
| 0x09 | 0x00090442 | ConnectNetwork (old) | missing | |
| 0x0A | 0x000A0000 | DisconnectNetwork | handled | *confirmed* |
| 0x0B | 0x000B0000 | GetConnectionStatus | handled | clears `changed` after each read |
| 0x0C | | (two unused words) | stub | |
| 0x0D | 0x000D0040 | GetNodeInformation | handled | |
| 0x0E | 0x000E0006 | DecryptBeaconData (old) | missing | |
| 0x0F | 0x000F0404 | StartScan | handled | *confirmed*; blocks 300 ms guest |
| 0x10 | 0x00100042 | SetApplicationData | handled | max 0xC8 bytes |
| 0x11 | 0x00110040 | GetApplicationData | handled | |
| 0x12 | 0x00120100 | Bind | handled | *confirmed*; max 16 binds |
| 0x13 | 0x00130040 | Unbind | handled | |
| 0x14 | 0x001400C0 | PullPacket | handled | *confirmed* |
| 0x15 | 0x00150080 | SetMaxSendDelay | acked, no-op | |
| 0x17 | 0x00170182 | SendTo | handled | *confirmed*; max 0x5C6 bytes |
| 0x1A | 0x001A0000 | GetChannel | handled | |
| 0x1B | 0x001B0302 | InitializeWithVersion | handled | *confirmed* |
| 0x1D | 0x001D0044 | CreateNetwork2 | handled | *confirmed* |
| 0x1E | 0x001E0084 | ConnectNetwork2 | handled | *confirmed*; reply deferred until `Welcome` |
| 0x1F | 0x001F0006 | DecryptBeaconData | handled | Zakuro sends nodes in the clear |
| 0x16, 0x18, 0x19, 0x1C | | unnamed | acked, no-op | (`uds.rs:472`) |
| 0x20 to 0x22 | | Flush, SetProbeResponseParam, ScanOnConnection | acked, no-op | |
| 0x23 | | (unnamed) | replies 0 | |

A static scan of the reference dump's code agrees with the table. The
ARM11 has no MOVW/MOVT, so 32-bit IPC header words sit in literal pools,
and searching the code for each one as a little-endian word finds
`InitializeWithVersion`, `CreateNetwork2`, `ConnectNetwork2`,
`DecryptBeaconData` (0x1F), `StartScan`, `Bind`, `PullPacket`, `SendTo`
and `GetConnectionStatus`. The old `Initialize`, `CreateNetwork`,
`ConnectNetwork` and `DecryptBeaconData` (0x01, 0x04, 0x09, 0x0E) don't
appear, so the three commands Zakuro lacks are almost certainly unused.
Code can also build a header with `MOV`/`ORR`, so a missing word is
strong evidence but not proof, and the runtime trace below has the final
say. The `SetApplicationData` word (0x00100042 in the table) didn't
appear either. Either the game doesn't call it, or the header word in the
table is wrong; the trace will tell.

## Measuring what the game uses

The first job of Phase 2, before any code changes, is a trace:

1. Add one `log::debug!` at the top of `uds::handle` with the command ID,
   the calling thread and the result word written back. Use a `uds-trace`
   target so it can be turned on alone.
2. Run three instances through the loopback harness
   ([netcode.md](netcode.md#loopback-harness)), go through the Local Play
   menu, start a stage, clear one room, quit to the lobby.
3. Out of the log, produce:
   - the set of command IDs used, diffed against the table above;
   - for each `Bind`: channel, receive buffer size, node filter;
   - for `SendTo`: per-channel packet sizes and send rate per second, split
     by lobby and gameplay;
   - every non-zero result returned, and where the game went next.

The numbers from step 3 settle the transport questions in
[netcode.md](netcode.md). They also tell us how much bandwidth a relay
server needs per room.

## What is inside the game

The game links Nintendo's Pia networking library, which sits on top of
UDS for local play and on NEX for online play. The reference dump's code
contains `nn::pia::common`, a Pia `Session` with a `maxSilenceTime`
checked against `NN_PIA_SESSION_MAX_SILENCE_TIME_MIN`/`_MAX`, and the
`nwm::UDS` service name ([reference-build.md](reference-build.md)).
Haiku reports the same arrangement for Fire Emblem Fates (Haiku's
`netplay/mod.rs:1-20`). So:

- the game never touches UDS packets directly; Pia owns the binds and adds
  its own reliability, keep-alive and clock-sync on top;
- Pia's keep-alive and timeout values were chosen for a local radio link
  with latency of a few milliseconds. Internet latency through a relay is
  the main risk to Local Play over the network. The session's
  `maxSilenceTime`, how long a peer may stay silent before it is dropped,
  is the first value to find: where the game sets it, and to what (see
  [netcode.md](netcode.md#latency-budget));
- clock sync messages may be what decides whether a peer gets dropped, so
  the trace should flag any packet type that looks periodic and tiny.

The range check is in the session setup routine at `0x0047EDEC`. It
loads the value from the setting it was given and compares it at
`0x0047EFFC` against `0x3E8` and at `0x0047F074` against a pool word of
`0x7530`. So `NN_PIA_SESSION_MAX_SILENCE_TIME_MIN` is 1,000 and `_MAX`
is 30,000, which reads as milliseconds: a peer may stay silent for 1 to 30
seconds. The routine also stores 30,000 and half of it, 15,000, in the
session object. The value the game itself picks isn't a constant in the
code; it arrives in the setting. Read it in the Phase 2 trace, from the
argument of `0x0047EDEC` when a Local Play session starts.

## Gaps and edge cases

### Wireless off until a room is joined

Upstream's `handle` returns `false` with no room, so the game reports
wireless as off, and the player has to join a room *before* opening
Local Play. Haiku avoids that order with an override at its game's
Local Battle entry that tells the frontend a battle is starting.

Here the UDS calls themselves are the trigger, with no game-specific
override. While a room server is set (`UdsState::online`, set each frame
by the program):

- `InitializeWithVersion` succeeds without a room.
- `CreateNetwork2` with no room writes the wireless-off error as its
  reply and puts the thread in a wait of up to 15 s, the way
  `ConnectNetwork2` waits for its host. `room_wanted` then asks the
  program for a room. Once it's in one, `room_ready` puts the network up
  on the room's MAC and writes success over the reply; if it can't get
  one, `room_failed` wakes the thread with the error.
- While the game's wireless is on and in no network (`looking`), the
  program fetches the list of public rooms every 3 s and hands it over
  with `take_listed`. Each room carries its host's beacon, and a scan
  returns them next to any beacons heard in a room.
- `ConnectNetwork2` to a listed host asks for that room by its code, and
  the `Join` goes out once the program is in it. The join waits 15 s
  longer for that.
- A host's beacon also goes to the room server for the list, once a
  second at most and only when it changes. Ending the network clears it.

The fields behind this stay out of save states, which keep the layout
they had before. A state saved during one of these waits forgets it,
and the title's call times out.

`zakuro_core::online::GameRooms` is the program's side: it opens or
enters the room on a thread of its own when asked, fetches the list, and
leaves a room it got this way once the game has had no network for
10 s. The program and the test harness both use it.

### A room that closes mid-game

If the room connection drops, the next `tick` ends the network with
reason `LOST` (`uds.rs:848-852`). That is the right status code. What the
game does with it (back to the lobby with an error, or a hang) needs
testing, since the game may expect individual peers to leave first. The
test: kill the relay during a stage.

### Host migration

UDS has none, and neither does the game: if the host leaves, the session
ends. Don't add migration in the transport. When the P2P path is used,
whoever hosts the UDS network must also be the best-connected peer, so the
lobby should suggest a host rather than default to whoever clicked first.

### Join replies run on a different call

`ConnectNetwork2` writes a timeout result first, puts the thread into a
wait, and the `Welcome` handler later overwrites the reply in that
thread's TLS command buffer (`uds.rs:591-613`, `uds.rs:936-940`). Anything
that saves state mid-join (save states, the replay recorder) has to keep
`joining` consistent with the waiting thread. `UdsState` derives
`Serialize`, so it does, but a save state that is loaded in a different
room session will point at a host MAC that no longer exists. Disable save
states while in a UDS network.

### Queues that overflow

Each bind keeps 256 packets (`uds.rs:978`) and the room inbox keeps 4096
(`room.rs`, receiving thread). If one instance stalls (shader compile, a
recompile running in the background, a breakpoint), packets will be
dropped from the front of the queue. A real radio drops packets too, so
the game tolerates some loss, but a burst of hundreds in a row is not
something hardware produces. Log each drop and count them in the
loopback runs.

### Mixed builds in one room

The room checks Zakuro's protocol version (`room.rs:22`,
`room.rs:175-176`), not the game. Two players on different regions,
different updates, or different override sets will connect and then
desync. Send a build fingerprint (title ID, code hash, override-set hash)
in the room `Hello`, and refuse a mismatched member with a readable
reason. See [netcode.md](netcode.md#build-fingerprint).

### Download Play

The game can run multiplayer from one copy through Download Play, and
the cartridge carries the child (partition 2, 23.9 MB). Zakuro
implements `dlp:SRVR` over the same room (`services/dlp.rs`,
`download_play.rs`). It is out of scope for the first release (every
player has their own dump), but nothing in the transport work should
break it: the `Dlp*` messages travel next to the UDS ones
(`uds.rs:80-99`, dispatched at `uds.rs:839`).
