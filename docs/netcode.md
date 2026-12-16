# Netcode: carrying local wireless over the internet

[uds.md](uds.md) covers the service the game talks to. This document covers
what is under it: how UDS traffic gets from one PC to another, the two
connection modes, the standalone server, and the timing problems.

References are to Zakuro `14e5786`.

## What upstream has

`room.rs` (468 lines) is a star relay over TCP:

- `room::Server` listens on TCP 24873 by default (`room.rs:20`) and
  starts a thread per member (`room.rs:126`). It assigns each member a
  locally administered MAC, `02:5A:4B:xx:xx:xx` (`room.rs:193`), and
  forwards each `Packet` to the member it names or to everyone
  (`room.rs:207-217`). It never decodes what a packet contains.
- `room::Connection` is the client side. Sending runs on its own thread, so
  the emulated console never blocks on the network (`room.rs`, "room
  sending" thread). Incoming packets wait in an inbox capped at 4096.
- `room::Link` is what the console holds (`zakuro-core/src/lib.rs:175`, `system.room`).
  It exposes four calls: `mac()`, `open()`, `send(to, body)` and
  `receive()`. `uds.rs` and `dlp.rs` use only those.
- Framing: a 4-byte little-endian length, then a postcard message, at most
  64 KiB (`room.rs:24`, `room.rs:52-70`). Nagle is off on both ends.
- The desktop app can host a room in its own process (`zakuro/src/lib.rs:1518`)
  or join one by address (`lib.rs:1534`). The headless example
  `zakuro-core/examples/boot.rs:91-108` does both from environment
  variables.

That covers "direct host" today, as long as the host has a forwarded TCP
port. Everything below adds to it without changing `uds.rs`.

## Playing over the internet now

Three players on different networks can already meet over the TCP room
(what has and hasn't been tried is under Tested). Only one PC has to be
reachable from the internet: the one holding the room. The others connect
out to it, so their routers need nothing.

### Who holds the room

Either one of the players, or any PC with a port open, such as a friend's
machine or a small VPS. Windows asks to let the program through the
firewall the first time the port opens; say yes, and on a network Windows
counts as public, allow it there too, or players outside can't get in.

```powershell
# a player hosts and plays, the router forwards TCP 24873 to this PC
Tri-Force-Madness.exe --room-host --nick Red <rom>

# or a room on its own, no game and no window, on a PC everyone can reach
Tri-Force-Madness.exe --room-server 24873
```

`--room-server <port>` holds a room open until the program is closed. It
prints the address players on the same network join with and, as members
come and go, who is in the room. The first member to arrive sets the
build everyone needs, as with any room. The room only passes packets
along, so it doesn't matter which player creates the team in the game.

When a player hosts, the Multiplayer window now gives the address others
on the same network join with (`192.0.2.10:24873`, say), next to the port.
Players elsewhere use the host's public address and the same port.

### Joining

```powershell
Tri-Force-Madness.exe --room 203.0.113.7:24873 --nick Green <rom>
```

or the address in the Multiplayer window's Join box, or an invite on
Discord, which joins on its own ([pc-features.md](pc-features.md#discord)). A host name works
too (`myroom.example.net:24873`). Rooms listen on IPv4, so a name that
gives an IPv6 address first is joined at its IPv4 one. Then Local Play from the sage, as on a
3DS: one player picks Create a team, the other two Join a team.

### Tested

On one PC, with three headless runs of the test harness (Zakuro's boot
example with this program's patches built in), each loading a state at
the sage's Local Play question. One creates a team, two join it. The
joiners always joined at the PC's network address, not 127.0.0.1, so
their traffic went through the network stack the way a LAN player's does.
The room was either a `--room-server` or the first instance hosting it
in-process, as `--room-host` does. The delays went
through `tools/netem.py`, a TCP proxy between each member and the room:

```powershell
Tri-Force-Madness.exe --room-server 24890
python tools/netem.py --listen 24895 --to <lan address>:24890 --delay 50 --jitter 10
# the three runs join <lan address>:24895
```

The proxy sits on each member's link to the room, and a packet from one
console to another crosses two links. So `--delay 50` means about 100 ms
one way between consoles, a 200 ms round trip.

| Room, proxy on each link | Between consoles, one way | Team formed | Three heroes in the Hytopia lobby |
|---|---|---|---|
| a player hosts, none | under 1 ms | yes | yes |
| a player hosts, 50 ms ± 10 on the joiners' links | about 50 to 100 ms | yes | yes |
| room server, none | under 1 ms | yes | yes |
| room server, 25 ms ± 5 | about 50 ms | yes | yes |
| room server, 50 ms ± 10 | about 100 ms | yes | yes |
| room server, 120 ms ± 20 | about 240 ms | yes | yes |
| room server, 50 ms ± 10, 3% stalls of 300 ms | about 100 ms, spikes to 400 ms | yes | yes |
| room server, 50 ms ± 10, every link cut each 15 s | about 100 ms | yes | yes, after 3 cuts |

Each run was 2,600 frames (43 seconds) from the state, the cut run
3,200. Joiners pressed Join a team, then Select, at fixed frames. In each run all three
consoles showed "Allies have gathered!" and the three heroes on their
pads, and the bottom screens showed the three hero plates and the emote
panel.

To run it again, start each instance of the harness with its own:

- `ZAKURO_NICK` (Red, Green, Blue) and `ZAKURO_DATA` folder;
- `ZAKURO_ROOM=<address>:<port>`, or `ZAKURO_ROOM_HOST=<port>` for the
  one that hosts;
- `ZAKURO_REALTIME=1`, so the three keep the console's pace;
- `ZAKURO_LOAD=<state>`, a state saved at the sage's "Local Play, you
  say?" question, with its first answer, Create a team, highlighted;
- `ZAKURO_INPUT`: `21520:A` for the one creating the team, and
  `21520:DOWN,21540:A,22100:A,22300:A,22500:A` for the two joining (the
  frames count from the state's, 21499 here);
- `ZAKURO_DUMP_AT=23200,23800`, and a `TEMP` folder of its own: the
  screens are written to the temporary folder, and three instances
  sharing one overwrite each other's.

- A stall is how loss looks over TCP. The lost segment is sent again
  after a few hundred milliseconds and everything behind it waits.
- On a cut, each member lost the room and was back in its seat in the
  same second (`GRACE`, see below), and the lobby stayed together. The
  first cut came while the joiners were still joining.
- Frame times stayed flat. The worst frame in each run, 140 to 550 ms,
  was no worse with the proxy than without it.

Not tested yet: a stage, which sends far more than the lobby, and two
real machines on different networks. A home router that doesn't hairpin
can't reach its own public address from inside, so the second test needs
a player outside the network, or a VPS.

### Still missing

- A host behind NAT without a forwarded port. The host or the room
  server needs one open TCP port. UPnP IGD, NAT-PMP and PCP
  would open it on their own. The test network's router answered
  neither an SSDP search nor a NAT-PMP request, so this can't be tested
  here. Haiku's `nat.rs` has all three.
- The public address. The host is told the address for its own network
  only. Finding the public one takes STUN or the router (UPnP's
  `GetExternalIPAddress`), as above.
- Codes. Players pass an address around. A short code needs the
  rendezvous server; a code that carries the address needs no server
  (Haiku's `code.rs`).
- Getting back in after a crash. A member whose program closes
  without its `Leave` reaching the room keeps their seat for 30 s.
  Starting again under the same name within that time is refused with
  "someone in the room has that nickname". It showed up in testing when
  the proxy was stopped before a run's `Leave` got through.
- Joining from the game's menus. The room is joined from the
  Multiplayer window or the command line, before Local Play. The plan in
  [uds.md](uds.md#wireless-off-until-a-room-is-joined) moves that to the
  game's own Create a team and Join a team.
- The rest of this document: the UDP transport, hole
  punching, the relay, the build fingerprint beyond the build string, and the
  latency budget for a whole stage.

## Prior art: Haiku's netplay

Haiku (the Fire Emblem Fates port, MIT licensed like Zakuro and
3dsrecomp) already solved half of this problem for two players. In its
vendored Zakuro:

- `room.rs:428-480` adds `Link::external(mac, name) -> (Link, LinkEnd)`.
  `LinkEnd` has `take()` (what the console sent), `deliver(from, body)`
  and `close()`. The console still sees an ordinary `Link`, so UDS needs
  no changes.
- `netplay/` (2,355 lines) carries that link over UDP:
  - `transport.rs`: packets with a header, a reliable ordered channel
    with an ACK bitmap, PING/PONG keep-alive and BYE.
  - `crypto.rs`: an HKDF-SHA256/HMAC handshake, then ChaCha20-Poly1305.
  - `nat.rs`: UPnP IGD, NAT-PMP and PCP port mapping, plus STUN
    (default `stun.cloudflare.com:3478`).
  - `code.rs`: a Crockford base32 room code that carries the host's
    addresses, port, a 48-bit secret and a CRC16, so no server is needed.
- Its module doc states that Fire Emblem's Local Battle runs a Pia
  session over UDS, unchanged (`netplay/mod.rs:1-20`).

What it does not do: it is strictly two consoles (`HOST_MAC`, `JOINER_MAC`
and a single `peer: SocketAddr`, `transport.rs:422`), and it has no hole
punching, no relay and no server binary.

`tfh-net` therefore starts as Haiku's `netplay/` moved into a crate of
its own, with attribution kept, and grows from two consoles to three.
That gives us a working reliable channel and handshake, the riskiest part
of Phase 3, and leaves the work that is specific to this game.

## The seam: `Link::external`

Upstream's `Link` is a concrete struct with private fields
(`outbox: Sender<ToRoom>`, `shared: Arc<Shared>`), so no outside transport
can build one. We port Haiku's `Link::external`/`LinkEnd` into our Zakuro
fork as is. It is about 50 lines in `room.rs`, it doesn't touch `uds.rs`,
`dlp.rs` or the TCP room, and it's the one Zakuro patch the netcode needs.
It is also the first patch to offer upstream.

## Modes

```
uds.rs ──► Link ──► LinkEnd ──► tfh-net Session ──► one UDP path per peer
                                     │                 ├─ direct
                                     │                 └─ relayed via tfh-server
                                     └─ Rendezvous: a code that carries addresses (no server)
                                                   or a short code (tfh-server)
```

| Mode | Server | Works when | Data path |
|---|---|---|---|
| Direct code | none | the host's router accepts UPnP/NAT-PMP/PCP, or its NAT is open | UDP, joiners to host (Haiku's design) |
| Server code | `tfh-server` for the introduction | nearly always | UDP; joiners punch to the host |
| Relay | `tfh-server` | punching failed | UDP through the server |
| TCP room | the host, or `tfh-server --tcp-room` | a port is forwarded | upstream's room, unchanged |

The direct code is the "Direct Host / P2P" mode: the code itself carries
the addresses, so it needs no infrastructure at all. The server code is
for everyone whose router doesn't cooperate.

### Topology: star first

UDS is a star at the protocol level: the host owns membership, and the TCP
room is a star too. Clients can still address each other by node ID, and
Zakuro routes by MAC (`uds.rs:696-708`). Start with a star around the UDS
host: each joiner has one path to the host, and the host forwards
client-to-client packets.

This matches how Haiku's code connects (joiner to host), needs only
`N-1` punches, and keeps the host as the single source of membership. It
costs one extra hop on client-to-client traffic. The trace in
[uds.md](uds.md#measuring-what-the-game-uses) tells us how much of that
traffic exists. If it's a large share of the game's packets, and the
latency tests show it matters, add the third path (a mesh) then.

### Three consoles instead of two

What changes in Haiku's transport:

- The two fixed MACs become a table `node → (Mac, path)`, and the host's
  session gives each joiner `02:54:46:00:00:nn`.
- The host's `Session` holds a `Vec<PeerPath>`, each path with its own
  reliable channel, keys, RTT and state. A joiner's session holds one
  path.
- The host's session routes `LinkEnd::take()` output by
  destination MAC: to a peer, to all peers for `BROADCAST`, or to itself.
  Packets from one joiner to another are forwarded without decoding the
  payload.
- Each path gets its own handshake with keys derived from
  the code's secret and both endpoints' nonces, so one joiner can't read
  another's traffic to the host.
- The session's peer list feeds `members` on the shared
  side (shown in the room panel). UDS membership stays in `uds.rs`.

### Reliability

Keep Haiku's reliable, ordered channel for everything. The TCP room gives
the UDS layer reliable, ordered delivery, and `uds.rs` was built and tested
on that: a lost `Welcome` or `Peers` stalls a join until its 5 s timeout.
Per-path channels already avoid the main cost of TCP here, which is one
slow member holding up everyone's traffic in the relay.

A later, measured option: once the trace has identified the game's data
channels, send `Wireless::Data` on those channels unreliably. A radio
drops packets too and the game's own sync layer copes with that. Don't do
this without the trace, because a dropped `Join` and a dropped game packet
are very different failures.

### Hole punching (server code)

1. Each peer opens its UDP socket and registers with `tfh-server` over that
   same socket. The server records the public `ip:port` it saw, and the
   peer also reports its LAN addresses.
2. When a joiner arrives, the server sends the host and the joiner each
   other's candidates, and a fresh session secret.
3. Both send handshake packets to every candidate of the other every
   50 ms for up to 3 s, LAN candidates first. Haiku's joiner already does
   the sending half of this (`transport.rs:741`, a HELLO every 300 ms to
   every endpoint); the host now does the same toward the joiner.
4. The first completed handshake fixes the path as direct. If none
   completes, the path goes through the relay.
5. PING/PONG keeps the NAT mapping open and measures RTT.

Symmetric NATs (mobile hotspots, some carrier-grade NAT) won't punch.
Expect a few percent of paths on the relay, and design for it.

In server mode the server issues the session secret, so it could read the
traffic. Say so in the docs. Players who don't trust a server use the
direct code.

## tfh-server

A headless binary for a VPS or a home machine:

```
tfh-server --bind 0.0.0.0:24873 [--max-rooms 256] [--relay] [--tcp-room]
```

It does three jobs:

1. Rendezvous: one player creates a room and gets a code, and the others
   join with it. The server gives out codes of six characters, drawn from Crockford base32 with
   no I/L/O/U, so about 10⁹ of them. A code expires when its room is empty
   for 10 minutes.
2. Relay: it forwards `Data` between members of the same session that
   couldn't punch. It only forwards to addresses that completed `Hello`,
   which stops anyone using it as a reflector, and it never sends more
   bytes than it received.
3. TCP room, optional: `--tcp-room` also runs upstream's
   `room::Server` as is, for players on the plain Zakuro build or behind
   firewalls that block UDP.

Limits: a cap on rooms, members per room (UDS allows 16, the game uses 3),
packets per second per member, and an idle timeout. It doesn't log
payloads.

The relay carries very little. Once the trace has measured the game's
send rate, put the number here. A small VPS will carry a lot of rooms
either way, because the payloads are capped at 0x5C6 bytes
(`uds.rs:44`).

## In-game overlay

Players need a way to pick a room before the game asks for wireless, since
UDS reports wireless off with no room ([uds.md](uds.md#wireless-off-until-a-room-is-joined)).
The overlay is drawn on top of the game with the same UI layer Zakuro's
menus use (`zakuro/src/menus.rs`). Haiku's `zakuro/src/online_ui.rs` is
the starting point. Haiku shows the code when the game puts its network
up, and asks for one when the game starts scanning. That trigger fits
here too, because the game's own Local Play menu stays in charge:

- Host: creates a room on the configured `tfh-server` and shows the
  code with a copy button. Direct IP is under "advanced".
- Join: one text box for a code or an `ip:port`.
- Room panel: members, their RTT, and each path's state (direct or
  relayed), plus a build-mismatch warning.
- A toggle hotkey (default F1), and a notice when the game opens Local
  Play while no room is joined.

## Build fingerprint

The room protocol checks Zakuro's version only (`room.rs:22`). Our fork
extends `Hello` with:

```rust
struct Fingerprint {
    program_id: u64,     // from the exheader
    code_hash: u64,      // the same FNV-1a 3dsrecomp keys its hints by
    overrides: u64,      // hash of the override set compiled in
    netcode: u16,        // tfh-net protocol version
}
```

The server or host refuses a mismatch with a message the player can act
on, such as "Player 2 is on update 1.2, you are on 1.0". Without it, a
mismatched build shows up as a desync that looks like a netcode bug. The
change also bumps
the room `VERSION` in our fork, so plain Zakuro clients and ours can't
join each other's rooms by accident.

What the fork has so far is simpler: `Hello` carries a `build` string,
which the program names (`GameOverlay::build`, "Tri-Force-Madness" and
its version). The first member's build is the room's. A member on another
build is turned away with "the room plays on X and you have Y, everyone
needs the same".

The fork's room is at `VERSION` 3. Members carry:

- a `note`, a line the program shares with the room, used for the hero
  colours (see pc-features.md);
- a `ping`, the time a message takes to the room and back. The room sends
  every member a `Ping` each second, the member sends it back as a
  `Pong`, and the room tells everyone when a member's time moves by 3 ms
  or more. It shows by each name in the Multiplayer window and in the
  game window's corner while in a room, green under 80 ms, yellow under
  160 ms, red past that;
- `away`, set while the member is getting back to the room.

## Getting back into a room

A member whose connection breaks gets 30 seconds (`GRACE`) to come back
before the room lets their seat go. Meanwhile nobody sees them leave, so
the game's own network stays up.

- `Welcome` gives each member a key. Their program reconnects on its own,
  once a second, and says `Hello` with `rejoin`: the seat's MAC, the key,
  and how many packets it got from the room.
- Both sides number the packets they send and keep the last 4096. On
  rejoin the room sends again what the member never got, and the
  member, told by `Welcome` how many of its packets the room has, sends
  again what the room never got. A broken stream loses what was in it,
  so without this the game sees packets go missing, and it drops out of
  the team even after a short cut.
- Sends made while away wait. The game sees a pause and then everything
  it missed, as over a slow connection. A 3 second pause with nothing
  lost kept a two-player team together in the loopback harness.
- A member who leaves on purpose sends `Leave` and their seat goes at
  once. Their program closes only its sending half, because closing both
  with unread data resets the stream on Windows, and the reset can lose
  the `Leave`.

## Timing

### Guest time and wall time

Each instance runs its own emulated clock. Beacons, scan duration and the
join timeout are all in guest cycles (`uds.rs:37-41`). The network runs in
wall time. They agree only while every instance runs at full speed:

- Fast-forward speeds up guest time, so beacons and the game's own
  timers fire early on one side. Turn fast-forward off in our fork while a
  UDS network is up.
- Stalls (shader compilation, a background recompile, the OS paging)
  freeze one console's guest clock while packets keep arriving. Its peers
  see it go silent. Before going online: warm the shader cache, don't
  recompile in the background during a session, and log each tick longer
  than 50 ms with the UDS state at the time.
- Save states are disabled while in a network
  ([uds.md](uds.md#join-replies-run-on-a-different-call)).

### Latency budget

Nobody knows the number yet. It depends on timeouts inside Pia, above
all the session's `maxSilenceTime`, which Pia allows between 1 and 30
seconds ([uds.md](uds.md#what-is-inside-the-game)).
Find it by measurement:

1. Put a proxy between instances that adds delay, jitter and loss per
   path. For the TCP room that is `tools/netem.py`, which also cuts
   links. It stays a separate tool, so no test switch ships in the game.
2. Run the loopback harness through it at 0, 20, 50, 80, 120, 160 and
   200 ms one-way, then at 50 ms with 10 and 30 ms jitter, then at 1% and
   3% loss.
3. For each run, record: joined (y/n), stage started (y/n), desyncs or
   disconnects within 10 minutes, and how the game felt (rubber-banding,
   input lag).
4. The highest delay that passes cleanly is the budget. Show it in the
   room panel, with a warning on any path above about 80% of it.

If the budget turns out to be tight (under about 60 ms one-way), the
options, roughly from cheapest to most work, are:

- prefer direct paths and choose the host by lowest worst RTT;
- run a few `tfh-server` regions;
- find the game's timeout constants and patch them with overrides, in
  Phase 4, one constant at a time, measuring each.

### Loopback harness

Three instances on one PC, before any internet play:

```powershell
# 1 hosts the room in-process, 2 and 3 join it
Tri-Force-Madness.exe --data runs\p1 --room-host 24873 --nick P1 --focus-pad <rom>
Tri-Force-Madness.exe --data runs\p2 --room 127.0.0.1:24873 --nick P2 --focus-pad <rom>
Tri-Force-Madness.exe --data runs\p3 --room 127.0.0.1:24873 --nick P3 --focus-pad <rom>
```

- `--data` gives each instance its own saves (`zakuro/src/cli.rs:79`).
  Every save needs its own profile or the game may reject a join from
  "the same" player. Check that early.
- `--focus-pad` routes the one controller to whichever window has focus
  (`zakuro/src/lib.rs:1359`). Unfocused windows keep running.
- `--room-host`, `--room` and `--nick` are flags our launcher adds,
  mirroring the `ZAKURO_ROOM_HOST`, `ZAKURO_ROOM` and `ZAKURO_NICK`
  variables in `examples/boot.rs:91-108`.
- `ZAKURO_REPLAY=file` plays a recorded input file
  (`zakuro/src/lib.rs:734`). It can walk the two idle instances through
  the menus. It won't reproduce a multiplayer session exactly, because
  packet arrival isn't tied to frames, so use it for smoke tests only.

Three instances use three times the CPU. If the machine can't hold 60 fps
on all three, the slowest one drags the session and the results tell you
about the PC rather than the netcode. Check frame times first.

## Security

- Room passwords travel in the clear over the TCP room. Codes are the
  access control in the UDP modes. Treat neither as private, and say so in
  the UI.
- Everything decoded from the network is untrusted. Postcard decoding is
  bounded by the 64 KiB frame cap (`room.rs:24`). `tfh-net` caps UDP
  datagrams at 1400 bytes, rejects unknown sessions before decoding, and
  fuzzes the header and `Wireless` decoders with `cargo fuzz`.
- The relay only forwards between peers that completed a handshake with a
  server-issued token, so it can't be used to amplify traffic.
