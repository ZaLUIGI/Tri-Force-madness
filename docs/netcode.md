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

Players meet in a room on a room server, `tfh-server`, that runs on a
machine everyone can reach. Every player connects out to it, so no
player's router needs a port opened and nobody needs anyone's address.

### From the game's own menus

Local Play at the sage works as on a 3DS, with no window to open first.

- **Create a team** has the sage ask whether the team is open to all
  heroes or only to friends who know its code. **Open to all** opens a
  public room on the room server, **Friends only** a room that isn't
  listed. The sage says the team has been created once the room is
  open, which takes about a second.
- **Join a team** has the sage ask whether to find a team or take a
  code. **Find a team** lists the teams of everyone running the same build:
  the public rooms' networks show in the game's own list of teams, and
  picking one comes into that room. A friend who invited the player
  through Discord shows there too, since the invite puts the player in
  the room first.
- Leaving the team, or the game ending its wireless, leaves the room
  once the game has had no team for 10 seconds. The wait covers the game
  starting its wireless again between places.

If the room server can't be reached, Create a team gets the sage's own
connection error, as a 3DS with wireless off would.

A team kept to friends shows its code under the sage's line once it's
made, and on the pause menu's Tri-Force-Madness page with a Copy button
for as long as the room is open. A friend who picks **I have a code**
types it in a box over the bottom screen while the sage waits, with the
game's buttons off meanwhile. Enter gives the code and Escape gives
none. Case, dashes and spaces don't matter. The program enters that
room by its code, and the game's scan then shows only that room's team,
so no public team can be picked by mistake. A code no room has, or text
that isn't a code, gets the sage's line that no team answers to that
code, in place of the connection error. The program learns the answers
from the sage's lines of ours in his text box
(`crates/tfh/src/team_code.rs`) and tells the UDS service before the
game opens a room or scans.

The UDS service does this from the game's own calls (see
[uds.md](uds.md#wireless-off-until-a-room-is-joined)), and
`zakuro_core::online::GameRooms` opens, enters and leaves the rooms on
threads of their own so the game keeps running. A room's opener sends
the server its network's beacon, at most 1 KiB and once a second when it
changes, and the server hands it out with the list of public rooms. The
beacon carries what a 3DS nearby would see: the network's settings and
each member's 3DS name.

A listed beacon comes from a stranger and ends up in the game's memory,
so it's checked twice. The server keeps a room's beacon only if it
decodes and its tags fill it exactly. Each player's program reads it
back into a network and its nodes (at most 16, the application data no
longer than its tag allows) and builds the beacon again from those; it
reaches the game only if that gives the same bytes, hash included.

The program asks for the list every 3 seconds while the game's wireless
is on and in no team, twice as long each time the list comes back the
same, up to every 15 seconds. Asking for the list costs no try, so a
player who waits at the menu for a long time isn't slowed down when
they then open or join a room. A list that slow can miss a team made a
moment ago, so when the game scans for teams and the list is more than
a second old, the scan waits for a fresh one, at most 3 seconds.

The program looks up the room server's name once, as soon as the game
runs, and keeps the address. A first lookup took more than 4 seconds on
one PC, and the game gives a room 15 seconds before Create a team
fails. After a failed open or join the name is looked up again, in case
the server moved.

Rooms from the game's menus need room protocol 7, which has six-letter
codes. A build from before it can't use a server that has it: the server tells it "this version of
the game is older than the room server's, update it to play online",
and the updater brings it up to date. A newer build on an older server
is told the server is older.

### Rooms and codes

A room can also be opened or joined by hand, before Local Play, for a
room by code that isn't listed.

- **Open** in the Multiplayer window, or `--room-host`. The window shows
  the room's code with a Copy button. Ticking **Public** lists the room
  for everyone playing the same build.
- **Public rooms**, at the top of the Multiplayer window, lists those
  rooms with the opener's nickname and how many are in each, with a
  **Join** button. The list leaves out rooms that are full, whose opener
  has gone, or that run another build.
- **Join** with the code in the window's Code box, `--room <code>`, or a
  Discord invite ([pc-features.md](pc-features.md#discord)). Case and
  separators don't matter, `k7m q2x` works too.
- Then Local Play from the sage, as on a 3DS: one player picks Create a
  team, the other two Join a team.

A code has six letters, like `K7MQ2X`, taken from 32 that can't be
read as one another: no 0 or O, no 1 or I. The first three (`K7M`) name
the room on the server, one of 32,768. The last three are the room's
password, one of 32,768, and they never leave the players' PCs. The
joiner's program and the opener's run SPAKE2 on the password, with the
room's name bound in, so each guess at a password goes through the
opener's program and counts against the server's limit on tries. A
joiner with the right password proves it,
and the opener's program hands them the room's key, sealed. After that,
every packet between consoles is sealed with XChaCha20-Poly1305 under
that key, so the server passes along bytes it can neither read nor
change. A joiner with the wrong password is sent away by the opener's
program, and the opener is told "Someone tried to come into the room
with a wrong code."

The opener's Multiplayer window has **Send away** next to each member.
Someone sent away can't come back into that room: the server keeps
their address out until the room closes. Someone who leaves on their own
can come back with the code while the opener is still there. If the
opener leaves, the rest play on, but nobody new gets in.

A team made at the sage can't outlive its host. The game's network
belongs to the console that hosts it, and the game has no way to hand it
to another one: when the host's program closes or crashes, each other
player's game ends the team by itself about 10 seconds later, back alone
in the lobby with nothing left waiting on screen, and leaves the room.
So the room isn't passed on either. It drops off the list as soon as its
opener is gone, and anyone who types its code is told by the sage that
no team answers to it.

### Which room server

The source names no room server. A build takes its usual one from
`ZAKURO_ROOM_SERVER=host:port` at build time: the release workflow sets
it from the repository variable `ROOM_SERVER`, and a local build from
the same variable in the environment. Use a host name, so the machine
behind it can change. The Multiplayer window's **Room server** box or
`--server <host:port>` overrides it, and a build without one needs the
box filled in. Everyone in a room needs the same server.

A player can also be the room server for friends:
`Tri-Force-Madness.exe --room-server 24873` runs one with no game and no
window. That PC needs the port forwarded, and the others set its
address as their room server.

### Running tfh-server

`crates/tfh-server` is a small program for a Linux machine. It builds
on Windows with Rust's own linker:

```powershell
rustup target add aarch64-unknown-linux-musl x86_64-unknown-linux-musl
$env:CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER = "rust-lld"
$env:CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUSTFLAGS = "-C linker-flavor=ld.lld -C link-self-contained=yes"
cargo build --release -p tfh-server --target aarch64-unknown-linux-musl
```

(the same with `X86_64` for an Intel or AMD machine). Copy the program to
the server as `tfh-server-aarch64` or `tfh-server-x86_64`, next to
`crates/tfh-server/install.sh`, and run `sudo sh install.sh [port]`
there. The script:

- picks the program for the machine's processor;
- stops if another program already listens on the port;
- adds a `tfh-server` system user with no login and no home;
- writes `/etc/tfh-server.txt` the first time, and keeps it on updates;
- installs a systemd unit that runs as that user with `CPUQuota=50%`,
  `MemoryMax=256M`, `TasksMax=1100`, `LimitNOFILE=4096`, `Nice=10` and
  `IOWeight=50`, on a
  read-only system apart from its own state folder;
- opens the port in the machine's firewall: an iptables rule ahead of
  the REJECT that Oracle's Ubuntu images end `INPUT` with, saved with
  `netfilter-persistent`, or firewalld on Oracle Linux.

The cloud's own firewall is a separate step, done once in the Oracle
Cloud console: Networking, Virtual cloud networks, the machine's
network, Security Lists, the subnet's list, Add Ingress Rules, with
source CIDR `0.0.0.0/0`, protocol TCP and the port as the destination
port range. `sudo sh install.sh remove` takes it all away again,
firewall rule included, and leaves the settings.

The settings, with their defaults:

```
port = 24873
rooms = 100
members = 4
room kib per second = 256
tries per minute = 10
month gb = 1000
status = /var/lib/tfh-server/status.txt
```

- `rooms`: open at once. Past it, a new room gets "the room server is
  full, try again later".
- `members`: in one room. The game plays with three.
- `room kib per second`: what a room's members send through the server,
  all together, the member list and notes included. Past it, the server waits before reading more from the
  sender, so the game sees lag rather than loss.
- `tries per minute`: rooms one address may open or try to come into in
  a minute. A wrong code counts as 5.
- `month gb`: what the server passes in a calendar month (UTC). Once
  it's spent the server opens no more rooms until the month turns, and
  says so once in its log. Rooms already open play on. After a restart
  the month's count is read back from the status file.

`tfh-server status /etc/tfh-server.txt` prints the status file, which
the server rewrites every 10 seconds:

```
rooms = 1
members = 3
month = 2026-12
bytes = 951921
passed = 0.001 GB of 1000.0 GB
```

The log (`journalctl -u tfh-server`) has the start, the limits, and how
many rooms are open as they open and close. It never has an address, a
nickname or a code.

Everything goes through the server for now. Direct UDP paths between
players, with the server as the fallback, come next (see [Hole
punching](#hole-punching-server-code)). Until then, a spent month means
no new rooms at all.

### Traffic

Measured on one PC with three headless runs through `tfh-server`, in
the Hytopia lobby: 952 KB passed in 45 seconds, about 21 KB/s for a team
of three, or 7 KB/s for each console. That is the packets' own bytes;
TCP and IP headers add to it. At that rate a team uses about 76 MB an
hour, and 1,000 GB a month covers about 13,000 team-hours, around 18
teams playing day and night. A stage hasn't been measured yet and sends
more than the lobby. Whatever it sends, `room kib per second` holds a
room to 256 KiB/s.

### Tested

On one PC, with three headless runs of the test harness (Zakuro's boot
example with this program's patches built in), each loading a state at
the sage's Local Play question. One opens the room and creates a team,
two come in with its code and join the team. The room server was
`tfh-server`, and the delays went through `tools/netem.py`, a TCP proxy
between each member and the server:

```powershell
tfh-server.exe <settings with port = 24890 and tries per minute = 60>
python tools/netem.py --listen 24891 --to 127.0.0.1:24890 --delay 50 --jitter 10
# the three runs use 127.0.0.1:24891 as their room server
```

All three runs come from the same address, so the test server allows
more tries a minute than the default. The proxy sits on each member's
link to the server, and a packet from one console to another crosses two
links. So `--delay 50` means about 100 ms one way between consoles.

| Proxy on each link | Between consoles, one way | Team formed | Three heroes in the Hytopia lobby |
|---|---|---|---|
| none | under 1 ms | yes | yes |
| 50 ms ± 10 | about 100 ms | yes | yes |
| 50 ms ± 10, every link cut each 15 s | about 100 ms | yes | yes, after 3 cuts |

Each run was 2,600 frames (about 45 seconds) from the state. On a cut,
each member lost the room and was back in its seat in the same second,
and the lobby stayed together. The room before codes and sealing (the
same TCP star) was also run at 25 and 120 ms each way and with 3% stalls
of 300 ms, and formed the team every time; sealing adds 25 bytes to a
packet.

To run it again, start each instance of the harness with its own:

- `ZAKURO_NICK` (Red, Green, Blue) and `ZAKURO_DATA` folder;
- `ZAKURO_ROOM_SERVER=<host>:<port>`, and `ZAKURO_ROOM=open` for the one
  that opens the room. It prints `in the room <code> as Red`, and the
  other two get `ZAKURO_ROOM=<code>`;
- `ZAKURO_REALTIME=1`, so the three keep the console's pace;
- `ZAKURO_LOAD=<state>`, a state saved at the sage's "Local Play, you
  say?" question, with its first answer, Create a team, highlighted;
- `ZAKURO_INPUT`: `21520:A` for the one creating the team, and
  `21520:DOWN,21540:A,22100:A,22300:A,22500:A` for the two joining (the
  frames count from the state's, 21499 here);
- `ZAKURO_DUMP_AT=23200,23800`, and a `TEMP` folder of its own: the
  screens are written to the temporary folder, and three instances
  sharing one overwrite each other's.

The same three runs then walked the team through the lobby, each hero
driven from its own console with the circle pad. All three climbed the
stairs at the back together and stood on the Triforce emblem, and the
three consoles showed them in the same places at the same frames. The
course manager's address matched on all three. While the heroes moved,
the server passed about 39 KB/s for the team, 13 KB/s a console, about
twice the idle lobby's rate.

Standing on the emblem in a row never opened the area select. Each hero
has to stand on a triangle of its own: one on the top triangle, one on
the bottom left and one on the bottom right. Then every console shows
"Vote for an area!", and each player confirms the area, then the level,
then the outfit, with A each time. The room needed nothing more: from
the sage's question, the three runs reached Deku Forest 1 in about
3,800 frames. In these runs the host (Red) plays the green hero and the
first to join plays the red one. From the back wall above the emblem,
the host held the circle pad down for 24 frames, the red hero down-right
for 12 and down for 6, and the blue hero down-right for 12 and down for
18. Each started after the one before had stopped, so they didn't
collide.

A player's report, not a measurement: three game windows on one PC
played Woodlands 1 through a local `tfh-server`. One opened a public
room and the other two came in from the list, and the server showed
three members. The player saw no desync or other problem, and the
logs have no room errors; the only warnings are a gamepad with no
mapping and the host's sound running dry once. Nothing was measured
in that session: no sync checksum, no traffic numbers and no added
delay.

Not tested yet: a stage's traffic and delay, a stage cleared, and two
real machines on different networks.

### Telling a team it's out of step

Once a second in a team, each program tells the others the course and
stage its console is on and how many frames that stage has run, 13
bytes in the room's own traffic (`Wireless::Program`, which no title
sees). A stage counts only after 120 frames without loading. The others
look at their own stage when it arrives. Five misses in a row from one
teammate log a `sync:` warning with both sides, show a notice, and put
a line on the Tri-Force-Madness page: the team is out of step with that
player, everyone needs the same version, and if they all have it,
recompiling the game from the library and making the team again is the
fix. The frame counts only go to the log.

In the loopback harness, three players walking around the lobby for
about two and a half minutes logged no warning. With one console made
to report the next stage, the other two each warned once, about five
seconds in, naming it.

The same harness then took the team into Deku Forest 1 and back, with a
temporary log of every miss. Four runs went from the lobby (course 1,
stage 3) into the forest (course 10, stage 1). One of them walked the
heroes about 25 seconds into it, and another left it through the host's
pause menu (Return to lobby). None logged a single miss. Each load
hides the stage from the check for a few seconds, and all three came
out of it within the same second. The host's frame count for the stage
ran about 45 frames behind the other two's, in the lobby and in the
forest alike. With one console made to report the next stage
only once it was in the forest, the other two warned about five seconds
in, with the notice, as in the lobby.

Later runs steered each hero by its place in memory and cleared the
first section: two heroes stacked and threw the third onto the tall
stump's button, one threw another onto the short stump, the third stood
on the ground switch, and all three walked onto the gateway. The stage
number stays 1 for the whole section and turns to 2 on every console
when the next one loads, with the frame count starting again from zero
(about 2,870 frames to 120 on the host). The load hides the stage for a
few seconds as before. Over 25 looks a console, the check logged no
miss. The second section opens once its eight Chuchus are gone. The game
counts the ones left in a byte at `0x327CFED4`, and each Chuchu's place
sits at `+0xAB74` in its own 64 KB block, like the heroes'. Swords took
the ones on the ground. A hero carried on another's head shoots at the
ledge height, so walking that pair along the ledges with the bow took
the count from 8 to 2 or 3, depending on the run. The rest walk on
terraces twice as high. A stack of all three, with the bow's gauge left
to fill first, shot the one on the strip behind the north block from the
ground in front of it. The one on the terrace above the first ledge
stayed out of reach from the ground below, so the section and the level
weren't finished. Through these runs, about 33 looks a console over
10,000 frames of the second section, the check logged no miss.

To keep the scripted heroes alive, a cheat in the data folder's
`cheats/0004000000176F00.txt` copies the team's most hearts into its
hearts once a frame while a course from 10 up is loaded:

```
[Hearts stay full]
*citra_enabled
D3000000 00000000
B06FE0D0 00000000
40000014 00000009
D3000000 30000000
DB000000 02C5BBF5
D8000000 02C5BBF4
D2000000 00000000
```

The hearts are a byte at `0x32C5BBF4` counted in quarters (36 for nine
hearts) with the most the team can have in the byte after it, at the
same address on all three consoles and in both sections. The number the
hearts bar draws from, at `0x32D65F74`, is only for the screen: writing
it changes nothing.

Moving a hero by writing its place from outside the game ends the
session. One console set its hero 12 units up; the hero hung in an
empty black view, then every console showed "Connection has been
interrupted" and left the room within the same second. The sync check
never saw a miss, because the game itself ended the session first.

A console on a mismatched library used to join a team with no message
on either side and showed no difference in the lobby. Each console now
also tells the others the game code it runs on (see "Build fingerprint"
below), so that case is caught the moment the team forms.

Each look also carries the team's hearts, so the check catches a team
whose games disagree on them, not only on the stage. The hearts sit in
the team's health record: `*(*0x7006CC + 0x34) + 4`, in quarter
hearts, with the most at `+5`. `0x7006CC` is the game's state (the
player's store is at its `+0x3C`, see pc-features.md), and every hero
points to the same health record. In every state tried, from the first
course to the forest, the record was at `0x32C5BBF0`. A hit reaches the
other consoles a moment later, so hearts can differ for one look; like
the stage, they need to differ five looks in a row.

Tried in the forest's first section with three consoles. With all three
agreeing, nobody warned. With Red's hearts held at 20 by a cheat while
Green and Blue stayed at 36, all three warned after five looks: Red
about Green and Blue, and both of them about Red. The game didn't put
Red's hearts back, so each console keeps its own count and a real drift
would stay visible.

Hero places aren't compared: each console sees the others' heroes a
moment late, by up to a second while they run. In a
stage, each hero's place is three floats (x, height, z) at
`0x3281AA34`, `0x3282AA34` and `0x3283AA34`, 64 KB apart, the same on
every console: the host's hero first, then the first and second to
join. In the lobby that address holds each console's own hero in its
own frame, so it can't be compared there.

### Recompiled code against the interpreter

A team can drift if a recompiled function computes something the
interpreter wouldn't: one console runs that function compiled, another
interprets it because its library lacks it. Two ways to look for that:

- One console, the same start and the same buttons, run once on the
  library and once on the interpreter, hashing each MiB of FCRAM every
  100 frames. Two runs on the same library matched for 11,000 frames,
  so runs repeat exactly. Walking through town, the library and the
  interpreter matched at frame 17,000; by 18,100 one heap block of
  about 32 KB (`0x31FA1000` to `0x31FA9000`) and a counter at
  `0x3000A2A4` differed, while the hero stood at the same place to the
  last bit on both. The two count CPU time a little differently, so
  allocations land in another order; the game's own state didn't
  change. A full memory compare can't tell a bug from that, so the
  game's own view (the hero's place and the hearts, every frame) is
  what to compare.
- A team in the forest's first section, Red and Green on the library and
  Blue on the interpreter, the biggest difference two consoles can
  have. Blue played the section through in step: no out-of-step
  warning, hearts the same on all three every frame, and the heroes at
  the same places on every console once the gateway was reached. Only
  the code check spoke, as it should.

So far no recompiled function has been seen to differ. These cover one
section; a longer stage with more enemies is the next place to look.

### Still missing

- Direct paths between players, with the server as the fallback.
- A stage's traffic, and the latency budget for a whole stage.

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

The room key still comes from the code's password between the players'
programs (see [Rooms and codes](#rooms-and-codes)), so a direct path or
the relay carries the same sealed packets and the server can't read
them either way.

## tfh-server

What runs now is under [Running tfh-server](#running-tfh-server): a TCP
star with codes, sealing and the limits. Still to add, for the UDP
paths:

1. Rendezvous over UDP: each player registers the public `ip:port` the
   server sees and their LAN addresses, and the server hands members of
   a room each other's candidates. Unlike everything else the server
   does, this one shares addresses between players, so it only happens
   between members the opener has let in.
2. Relay: forwards between members of a room that couldn't punch, only
   to addresses that completed a handshake, so it can't be used as a
   reflector, and never more bytes than it received. The relay and the
   TCP star count against the same monthly budget; once it's spent,
   only direct paths are offered.

The relay carries little: the lobby measured 7 KB/s a console (see
[Traffic](#traffic)), and payloads are capped at 0x5C6 bytes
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

The build string names the program, not the game code it runs, and a
room opened before a game starts (`--room-host`, or the Multiplayer
window) has no game to name. So the game code is compared inside the
team instead, by the sync check (`crates/tfh/src/sync_check.rs`). Every
60 frames, while in a room, each console sends a message tagged `M`
holding its game update and the mark of its library
(`Library::mark` in `zakuro-core/src/recompiled.rs`): the codegen
generation and the mark of the program's C noted next to the library
when it was built (the `.program` file). The functions a library has
are left out on purpose: they grow with the hints each PC learns while
playing, and the interpreter runs whatever is missing the same way, so
two good libraries rarely have the same list.

A console that hears another code warns at once, once per teammate,
with a notice and a line on the Tri-Force-Madness page naming the
teammate, both codes, and what to do (recompile from the library on
every console, then make the team again). It warns rather than leaves:
the program can't take a console out of a room.

Tried in the loopback harness, three consoles in the lobby, Blue on the
installed library (noted with the program's C) and Red and Green on one
without a note. Within a second of the team forming, Red and Green each
warned about Blue, and Blue warned about each of them, once. With all
three on the same library nobody warned. A library from an older build
with the same generation and the same note can't be told apart this
way; the app's version in the room's build string, and the warning at
game start about a library built without this version's C, cover the
usual way that happens.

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

A program that crashes or is closed without leaving can't come back to
its old seat: its packets would be numbered from 1 again and sealed
with the same key and MAC, so the others would drop them as replays.
Instead it gives the seat up and joins as someone new. While in a room,
the program writes `room-seat.txt` in its data folder every 5 seconds,
with the server, the room's name, its MAC and the seat's key, and
deletes it on leaving. A program that starts and finds the file between
8 and 30 seconds old takes the seat back with `rejoin`, asking for
nothing to be sent again, then sends `Leave`. The seat goes at once,
so the player's name is free again, and the team's host lets go of the
old console's node. The host also lets go of a node whenever its
member's seat is gone, so a team is never left full of someone who
won't come back. Talking to the sage again then joins the team like any
newcomer, on the lowest free node, which is the one the player had
before when only they left.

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

- No player's address is shown anywhere. The Multiplayer
  window shows the code and nicknames, a Discord join secret carries the
  code only, and neither the program's log nor the server's has an
  address. Players connect to the server, never to each other, so no
  player learns another's address. The server keeps each connection's
  address in memory to count its tries, a minute at most after its last
  try or until its member leaves. (A player who runs `--room-server`
  for friends gives them that PC's address, by choice.)
- A public room shows its whole code to everyone who runs the same
  build, so anyone can come in. Everything below still holds for it: the
  traffic is sealed, the opener can send anyone away and the server keeps
  them out, and tries are counted. Asking for the list costs no try and
  gives nothing that isn't public: codes, openers' nicknames and how
  full the rooms are. Players behind one router share an address, so
  sending one away keeps them all out of that room.
- The code's password is only 16 bits. What keeps it is that only the
  opener's program can check a guess, one per try. A
  wrong one is sent away, counts as 5 of the 10 tries an address gets a
  minute, and the opener is told. One address gets 2 wrong guesses a
  minute, about 11 days for half the passwords, with the opener told of
  every one. Many addresses guess faster; against that the opener has
  the notice and Send away, and a new room gets a new code. Treat a code
  like a party invite and open a new room once it has spread further
  than meant.
- The server can't be asked which rooms exist without
  spending tries: entering a name costs a try, and a made-up rejoin costs
  one too and gets the same answer whether the room is there or not.
  Someone who has a room's name but not its password gets a seat that
  only the opener hears from: their packets go to the opener alone,
  their nickname and notes don't show, and the seat is dropped after 15
  seconds unless the opener lets them in.
- Traffic between consoles is sealed as in [Rooms and
  codes](#rooms-and-codes), and each packet carries its sender's number,
  so one passed along twice is dropped. The server sees who is in which
  room by nickname, the notes members share (colour choices), the build
  string, pings, and the size and timing of packets, not their contents.
  The hello, with nickname, build and room name, travels in the clear;
  the password never travels at all.
- Only someone who proves the code gets the
  room's key and is heard by the others, and the opener can send anyone
  away. A member who has the code is a player like any other.
- A room takes only the build its opener has ("the
  room plays on X and you have Y"), and a server only its own protocol
  version.
- The server's limits in its settings, and the systemd
  unit's, keep it to its share of a machine shared with other services.
  A connection that never says hello holds a thread for 5 seconds;
  `TasksMax` caps how many.
- One address holds at most 16 connections, enough for a few players
  behind one router; any more are closed at once. Many addresses
  together can still fill the server.
- Each member has a thread that sends to them, so nobody waits on one
  who reads slowly or not at all. With more than 3 MiB waiting, or after
  10 seconds without an answer, a member counts as having lost the room
  and has the usual 30 seconds to come back.
- Every message counts against the room's traffic, one that reaches
  nobody too, and the packets kept for a member who lost the room stop
  at 2 MiB.
- If the server can't take a connection, for want of files or memory,
  it says so in its log and tries again. This hasn't been tried on a
  Linux machine that ran out of either.
- Every message is length-capped at 64 KiB before
  it's decoded, and a sealed packet that doesn't open is dropped.
- Whoever runs the server can see the above, refuse
  service, or drop packets, but can't read or forge what consoles send.
  There's no TLS on the TCP link.
