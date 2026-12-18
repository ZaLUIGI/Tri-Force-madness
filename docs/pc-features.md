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

The exe's icon is the player's own: an `.ico` at
`crates/tfh/assets/own-icon.ico` is built in when it's there, and the
window and taskbar keep it while the game runs. Git ignores that file,
so a picture that isn't the player's to share stays on their machine.
Built without one, the exe has Windows' plain icon, and while the game
runs Zakuro puts the game's own SMDH icon on the window.

With the top screen alone, the bottom one comes up over the lower middle
of the top one while the game waits for a touch, at 0.7 of the top
screen's scale, and goes when the game is done with it. Clicks on it
reach the game as touches. The game says what it wants through its
screens: the UI manager `*0x7019A4` keeps them in slots +0x14 to +0x8F,
each with a byte at +0x19 that isn't zero while it shows. Ten screens
are known to stay up without asking for a touch: the talk window, the
HUD, the top screen's layer, the place's name, the team's and the solo
panels, the loading cover and the stage's own (the vtables are in
`crates/tfh/src/touch.rs`). Any other screen that shows, such as the
outfit catalog (vtable 0x6D79A0, slot +0x68), brings the bottom screen
up. It goes through the fork's `GameOverlay::wants_bottom_screen` and a
`ScreenLayout::TopWithBottomOver` the backends draw like the others.

## Title screen

The title screen carries the port's name. "Heroes" in the logo is slashed
out, with "Madness" under it, and "by TeamNG3A" goes under the copyright
lines. `title.rs` makes the changes from the player's own files as the
game loads, the same way the talk changes are laid over the RomFS.

- The logo is the texture `Title_USen`, RGBA4 at 512 by 256, in
  `US/Demo/PictureStory_US.bch`. The logo sets its words on a dark brown
  plate with a thin white rim round the outside, so "Madness" gets the
  same: its letters grown by 6 pixels make the plate, which joins the one
  under "Heroes", and 2 more make the rim, drawn only where the logo is
  clear. The letters take the gold of "Tri Force", pale at the top to
  orange at the foot. "Heroes" gets a slash in ZELDA's red, edged in the
  plate's brown.
- "Madness" is set in Quattrocento Bold at 46 pixels, its right end under
  the end of "Heroes". The logo's lettering has no M, a, d or n to borrow.
  Quattrocento is under the SIL Open Font License; the font and its licence
  are in `crates/tfh/assets/fonts` and built into the program.
- The credit is a second line in the `codevelope` message of each
  language's `LayoutTitle.msbt` in `RegionBoot.szs`. That message's box,
  `T_TextBox_01` in `Mn_Title_T.bflyt`, only has room for 23 characters,
  so the layout gives it 128 bytes. Three lines don't fit under "Madness"
  in one column, so the copyright boxes go side by side and a little
  smaller (scale 0.6, the game has 0.75): `T_TextBox_00` on the left at
  (-88, -94), `T_TextBox_01` with the credit under it on the right at
  (45, -102).
- When the logo or layout can't be read, that part is left as the
  game made it and a warning goes to the log.

## Your name

The **Tri-Force-Madness** page in the pause menu starts with **Your
name**: a box with the hero's name and a **Change** button, in English,
French or Spanish after the console's language. Names are 1 to 10
characters (UTF-16 units, the console name's limit), trimmed, made of
what Latin-1 prints (space to `~` and U+00A0 to U+00FF, enough for
English, French and Spanish names), as the game's byte copy of the name
can't hold more. The name can be changed on your own, in town, and
never in a room. A notice says the new name, and the game saves it at
once, the quill showing, even with saving by itself switched off.

In the castle's hall and the town square, where the bottom screen shows
Hytopia's crest, a **Change name** plate sits in its lower right corner,
made like the update's plate on the title (see Updates) without the
badge. A touch on it opens a box over the bottom screen with the name in
it. Enter changes the name, Escape leaves it, and the line under the box
says what's wrong with a name the game can't take. The game gets no
buttons while the box is open. The plate goes away in the castle's rooms,
in a team and while the palette is open. The hall is course 1, stage 1,
and the town square course 2 (`travel.rs`). The plate was drawn over the
hall's bottom screen in all three languages; the town square and typing
in the box haven't been tried yet.

### Which names there are

- **The hero's name**, the one teammates see over your hero and on the
  team plates. A new save takes it from the console's profile name
  (CFG), which Zakuro fills from its nickname setting or `--nick`. After
  that the save's own copy is the name: a save booted under another
  console name keeps its own. So two friends who share one save share
  one hero name.
- **The room nickname**, the name the room server knows a player by,
  shown in the corner with each ping and in the Multiplayer window. A
  room turns away a second member with a nickname already in it. Zakuro
  takes it from `--nick`, then from the game program (here the hero's
  name), then from the nickname setting, then `Player`.

So with the hero's name as the room nickname, changing it on the page
changes both, and two friends from one save can come into the same
room once one of them has a new name.

### Where the game keeps it

- In the save buffer (`*(*0x700CB4 + 0x14)`) at +0x330, UTF-16, 16
  units with the end. The game's save gather (0x54AD2C) never writes it,
  so it stays as it is in the buffer, and the CRC over 0x200..0x19FC
  (+0x19FC) changes with it, which makes the game's own save write it.
- In the three player records, `*(*0x7006CC + 0x20)`, `+0x24` and
  `+0x28`, filled from the save at boot. Each holds the name twice: a
  UTF-16 copy through the pointer at +0x10 (its room in units at +0x14,
  0x40) and a byte copy through +0x9C (room at +0xA0, 0x40), where each
  UTF-16 unit keeps only its low byte (é is 0xE9). On your own all three
  hold your name.
- The console name, CFG's, sits at 0x319FF880 in the states used here.
  The game reads it only when it makes a new save.
- Some saves have the name a second time at +0x1620 (the player's own
  save, after playing in rooms); the test saves have zeros there. What
  writes or reads it isn't known yet. A renamed copy of such a save,
  booted again, held the old name only there in the buffer and nowhere
  else in memory, so a new name leaves it alone.

`crates/tfh/src/name.rs` writes the buffer's copy and both texts of each
record, on the frame after **Change** while the save manager is idle,
then asks `Autosave` for a save (`owe`), which asks as soon as a place in
town has settled and nothing moves the game, the comfort switch
notwithstanding. With a library built before `overrides/autosave.c` the
request goes untaken, and the name is written with the game's next own
save.

### Tested

Headless, from test folders only:

- From `gate-go.state`, saving by itself off: picking `Zoé Ñ` wrote the
  buffer and the three records (bytes `5A 6F E9 20 D1`), the game saved
  in the next two frames, and `SaveData.bin` had the name at 0x330 with
  a new CRC at 0x19FC.
- A fresh boot of that save (no state) filled all three records with
  `Zoé Ñ`.
- A fresh boot of an empty folder under the console name `Zoé Ñ` gave
  the same bytes in the save and the records as the rename writes.
- Three consoles from `e02.state`, so one save and one name for all:
  Green and Blue picked `Greeny` and `Bluey` on their own, then came
  into Red's room under those names, and the team formed. Red's plates
  read Bluey, the save's name, Greeny, and Green's the save's name,
  Greeny, Bluey. Red's pick made in the room was dropped and its name
  stayed. The records only ever hold each console's own name;
  teammates' names come over the game's own traffic when the team
  forms.
- The same run with console names `r1`, `g1` and `b1` gave the same
  plates, so the plates follow the save's name, not the console's.
- A copy of a save with the name at +0x1620, booted fresh in a test
  folder: renamed to `Newname`, saved, booted again: the three records
  and +0x330 held `Newname`.
- `chosen_nickname` in the fork has a unit test for the order of the
  room nickname.

When the room server turns a player away because another member has
their name, the game's own menus find no team, and the program says
why in the player's language: someone in that team already has your
name, change it on this page. The fork hands the refusal to the program
(`RoomChange::Failed`, `GameOverlay::room_failed`), and the program
knows it by the server's words, `zakuro::NICKNAME_TAKEN`. A unit test in
the fork's `online.rs` checks that a local room server refuses a second
`Linkle` in those words.

Not checked: a name changed while a teammate already holds the old one
in a formed team (the page doesn't allow it), and the refusal notice in
a window: the headless harness doesn't go through the frontend.

## Hero colours

Each player can recolour their hero at the costume shop or with the
sage in the castle's lobby, from a palette on the bottom screen (see
below and The sage's menu), or recolour the heroes from the
**Tri-Force-Madness** page in the pause menu, with a full colour picker:

- **Your hero**: the colour your hero wears, on your own and in a team,
  whichever of green, blue and red the game gives you there.
- **The team's colours, when you host**: green, blue and red for everyone
  in the room, and whether they overrule the players' wishes. On your
  own, blue and red are the Doppels' colours.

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

A colour left empty keeps the game's. In a room each player's hero wears
their own colour, and the host's team colours fill the heroes whose
players chose none. With `host decides = yes` the host's colours count
for every hero. The team after `mine` is only read by older versions.

Each player's note says which hero the game gave them: the game numbers
the consoles in its network, the host 1 and green, then blue and red in
the order they joined, and the fork's `zakuro::own_node` gives a
console its number. The host is the member whose note says green; before
a team forms, the first member in the list. The note also puts the
player's colour in place of their team's hero in `mine`, so an older
version, which reads `mine` as a wish, still draws it on the right hero.
Notes from older versions carry no team and count as a wish for the
hero `mine` names, the first to wish for one getting it.

How it works: every outfit model in `Common/Costume` (`link.bch` and the
36 `costume_*.bch`) keeps its picture three times, `main.1` green, `main.2`
blue and `main.3` red, plus `main.0`, the look a hero has on their own.
In a team the game shows one by the hero's colour index (0 green, 1 blue,
2 red). The copies colour the tunic, the cap and the hair; only `main.0`
has blonde hair. At boot, `crates/tfh/src/bch.rs` finds those
copies in the player's own dump. The fork's `zakuro-gpu/src/recolor.rs`
marks the texels where the copies differ and, as the
GPU's texture cache decodes one of them, tints those texels in the slot's
colour, keeping their shading. Nothing in the game's memory changes, so
the consoles can't fall out of step over it, and it works on both
renderers.

The hair is brighter than the cloth, so it gets its own shading. Measured
against the cloth's, it washed out to near white on dark outfits. The hair
is found in the model itself: `bch::triangles` reads the `main` material's
triangles and keeps those whose vertices are moved by the `hair_jnt` or
`sideburns` bones. Their texture coordinates mark the hair's texels in
every size of the picture. The hair then takes the chosen colour itself,
shaded around its own average.

The player icons come from `Lyt_Game.arc` the same way:
`IconPlayer_green_00`, `_blue_00` and `_red_00` (and the `_L00` large
ones) are one picture in three colours, with `IconPlayer_nomal_00` as the
look on one's own. `IconPlayerSummary` holds the three side by side, so
each 32 texel cell takes its own colour. The icons follow the room's
colours. On your own the menus show `IconPlayer_nomal_00`, in the colour
you wear.

Every other picture of a hero that the game keeps in green, blue and red
follows too:

- the stickers players send (`seal_link_g/b/r` and a number), in
  `Common/Icon/SealCommon.ctpk` and `billboardCommon.ctpk`, and the ones
  with words in each language's `Seal` and `billboard` packs inside
  `RegionBoot.szs`;
- the running heroes of the loading screens, `LoadingLink_g/b/r1` to `3`
  and `LoadingMane_g/b/r1` and `2` in `Lyt_Load.arc`. The loading screen's
  player icons are the same pictures as the menus'.

Shading lighter than the average heads for white, but never faster than
the colour itself grows. So a dark colour stays dark, with its folds and
strands still showing; heading straight for white washed its highlights
out. Even black keeps a little sheen.

Each player's choice reaches the others as a room note (`ToRoom::Note`,
which the room keeps for late joiners). Every PC then works out the same
colours from the same notes (`colours::resolve`).

The page is the fork's `GameOverlay::menu`, a button in the pause menu
that the program built on Zakuro names and draws.

Not recoloured yet: effects in `Player.ptcl`.

### At the costume shop

The greeting of the woman by the vase, who changes your outfit, gets a
fourth choice, **Change colour**, before
"Not right now." (which B picks, so it stays last). Her greeting after
you change outfits gets it too. It's there in English, French and
Spanish.

The game's text and talk flow are patched as the game loads, from the
player's own dump, and laid over the RomFS in memory
(`GameOverlay::romfs_files`), so nothing is written to the mods folder:

- `crates/tfh/src/shop.rs` reads `NpcDressWoman.msbt` from each
  language's `LanguageGame.szs` and `NpcDressWoman.msbf` from
  `RegionBoot.szs`.
- A greeting's last tag holds how many choices follow it (the next
  messages in order). The patch appends a copy of each three-choice
  greeting with the count at 4, its four choices, and one line of ours.
- In the flow, the greeting's message node points at the copy, and its
  branch asks the four-choice query (5) over a new slice of the branch
  table: her three ways plus ours, a message node for our line that leads
  on to her goodbye.
- `lms.rs` reads and writes MSBT and MSBF, `sarc.rs` and `yaz0.rs` the
  archives. `sarc.rs` writes each file back at the alignment it had, up
  to 0x2000: `RegionBoot.szs` also holds the particle effects
  (`Common/Effect/*.ptcl`), which the game uses where they sit, and an
  effect file moved off its alignment draws its textures as garbage (the
  spin attack's charge flash showed blocky coloured dashes). The patch checks the layout it expects at every step and
  leaves the game's files alone, with a log line, when anything differs.
- `romfs.rs` lays every character's change into the same archives, one
  pass for each language's text and one for the flows, so the costume
  shop and the soldier (see Fast travel) don't overwrite each other. A
  character whose files differ is left as made and the others still
  change.

Picking it makes her say "Let's find your colour!", and a colour palette
opens on the bottom screen while she says it. It looks like her
catalog: the shop's curtains and red slots, the gold cursor corners,
the wooden Back button, and the outfit the hero wears in each slot in
that colour. Sixteen colours sit on two pages (the arrows, L and R, or
running off a row's end), the first being "As made", the game's own.

- The hero wears each colour while the cursor is on it, so the top
  screen shows it at once. **Wear it** (A) keeps it, **Back** (B) puts
  the colour from before back. Slots, arrows and buttons can be touched.
- While it's open, no button or touch reaches the game, and the buttons
  that closed it stay held from the game until they're let go. Then she
  has a last line (see below), and says goodbye.
- Every piece is read from the player's dump as the palette first opens
  (`crates/tfh/src/art.rs`): BFLIM layout pictures from
  `Archive/Common/Lyt_Game.arc` (each stored turned on its side), the
  outfit's picture from `Common/Icon/Costume.ctpk`, and the game's
  `MessageFont.bffnt` from `RegionBoot.szs`. The font keeps a soft edge
  around each letter at just under half alpha. Button text draws only
  the letters, in the catalog's brown, and the colour's name draws the
  edge in a dark red under white letters.
- `crates/tfh/src/outfit.rs` finds the outfit the player's hero wears.
  The game keeps its three heroes at `*(*0x7006CC + 0x20 + 4 * hero)`,
  the player first; each one's look (`+0x8`) holds the outfit's number
  at `+0x64`. The game's list of outfit names at `0x72AC1C` turns the
  number into the name its model and icon files share
  (`costume_kokiri`, `link` for the Hero's Tunic). An outfit with no
  icon of its own shows the Hero's Tunic. Each time the palette opens on
  another outfit, its pictures are made again.
- The picture takes each colour the way the GPU recolours the outfit,
  keeping its shading. Which of its pixels change is learnt from the
  outfit's model (`Common/Costume/<name>.bch`): the texture's green,
  blue and red copies (`main.1` to `main.3`) differ where the team's
  colour is. The hues of those texels, read off the copy worn alone
  (`main.0`), are the ones that take the colour in the picture. Greys and
  near blacks have no hue and stay; so do lone pixels, which are the
  picture's noise. Checked by eye on all 37 pictures in four colours.
- Thirteen outfits wear the team's colour only on parts their picture
  doesn't show, so under 1% of the picture would change. For those,
  each slot's frame takes the colour instead, keeping its shading.
- Turning a page slides the slots across, the new page in from the
  side, over a fifth of a second (egui's `animate_value_with_time`).
  The slots are clipped to the space between the curtains.
- `crates/tfh/src/palette.rs` places the pieces where the catalog's
  layout (`Gm_ShopClothes_B.bflyt`) has them, in the bottom screen's
  320 by 240 points. The fork's `GameOverlay::bottom_screen` hook gives
  it the window spot for each point, for any screen layout and rotation.
  It draws through egui under Zakuro's own windows, and the touch still
  reaches `GameOverlay::input`, where the palette takes it. When only
  the top screen shows, the bottom one comes up over it while the
  palette is open.
- The text is in English, French and Spanish, in whichever language her
  line was. If the pieces can't be read, the hero colours page opens in
  the pause menu instead. The page still has the free colour picker and
  the team's colours for when you host.

#### What she says while you choose

While the palette is open she talks about the colour under the cursor,
in her own talk window on the top screen, typed the way the game types
all her lines. Each colour has its own line, with its name in the red
the game uses for words it wants you to notice: Yellow makes him a
fluffy little chick, White asks if that's grandpa, Orange catches
herself calling him vibecoded and works out where that came from. The
outfits page has a line of its own, and closing the palette gets one
for keeping the colour, one for going back, and one for trying an
outfit on. Her opening line stays until the cursor first moves. All of
it is in English, French and Spanish.

- The lines are written in `crates/tfh/src/shop_talk.rs`. `shop.rs`
  adds them to her text right after the palette's own line, so each one
  is that line's number plus its place. `lms::marked` turns a word
  between stars into the game's colour tag (group 0, type 3, colour 1
  for red, 0xFFFF to end it).
- Writing into the talk window's text changes nothing on screen: the
  window lays a message out once, into a layout text box, as it comes
  up. So the game is asked to show the line itself. The flow's two
  message nodes for the palette's line (one after each greeting, the
  last two nodes) get the line wanted as their message and themselves
  as the next node. An A pressed for the player then brings it up as her
  next line in the same talk, with the window's own typing and sound.
- The game loads every character's flow at boot and keeps them. The
  first time the palette opens, `shop_talk::find` looks through memory
  from 0x30000000 for an `MsgFlwBn` file ending in two message nodes for
  the line the window shows. That took under a millisecond in the runs
  below, and the place is kept for the next time.
- The talk window's text object (`*(window + 0x68)`) holds the number of
  the message shown at +0x1C. The window takes the first A only to
  finish her line, whether it's still typing or already typed out, so a
  second A follows 16 frames later while the number hasn't changed. Each
  A is held for two frames, because the game reads the buttons every
  other frame. The cursor has to rest on a colour for 12 frames before
  she starts on it, so holding a direction doesn't start every line on
  the way.
- As soon as a line of hers shows, both nodes get their own message and
  next node back. They only point elsewhere for the few frames between
  the A and her line coming up, so a state saved during the palette
  leaves her flow as made. After her last line, the player's next A goes
  on to her goodbye as before. The nodes are also put back if the talk
  window closes, or 120 frames after the palette closes whatever
  happens.
- In a room the palette's own line stays, and no A is pressed for the
  player: her text is only on this console, and nothing about the room
  changes.

#### Trying on outfits

The palette's top right corner has the catalog's wooden shirt button
(`BtnDescription00`, with the X icon), where the game's own catalog
keeps it. X or a touch on it turns to the outfits: one outfit at a
time, large in the middle, in the colour under the cursor, with its
name across the top the way the catalog shows a name. Every outfit the
game names can be tried, made or not.

- Left and right (the arrows, L and R too) go to the next outfit and
  back, round the list. Up and down go through the colours one by one,
  and the hero on the top screen wears each, as on the colours page.
- **Try it on** (A) closes the palette with the colour under the cursor
  and puts the outfit on the hero. After her goodbye the screen fades,
  the shop loads again, and the hero steps out of the fitting room
  wearing it, in their colour. It stays on until they leave the shop or
  try on another. Walking out the door, the next place loads the outfit
  they really wear.
- In a room, or anywhere the game can't travel for the player, the same
  button is **Choose**, and the outfit only shows on the bottom screen.
- **X** or the shirt button goes back to the colours with that outfit in
  all sixteen slots. **Back** (B) goes back to the colours with the
  outfit they showed before.
- The game numbers its outfits 0 to 35 (36 and up are downloads with no
  name), and the number is also the outfit's message in
  `CostumeName.msbt` and its recipe in `Costume.byaml`. `outfit::names`
  reads every number's file name from the list at `0x72AC1C` as the
  palette opens. The names come from each language's `CostumeName.msbt`
  in `RegionBoot.szs`. The pictures are made the same way as for the
  worn outfit, in all sixteen colours, each time another outfit shows.

How the hero wears it (`outfit::TryOn`): the game loads the heroes'
outfit models with each course (`0x57A708` calls `0x1C0060`, which loads
all three from each hero's `look + 0x64`), so writing another number
there changes nothing until the next load. The game's own fitting room
changes outfits the same way: the stage behind the blue curtains, then
"Loading..." back into the shop at entrance 1, next to the curtains.

- The program asks for that same travel, (3, 2, 1), through the fast
  travel mailbox (`travel::FITTING_ROOM`), so it needs a library built
  with `overrides/travel.c`. Without one the request is dropped after
  600 frames as for the soldier, and nothing is written.
- Only once the override has taken the request does the tried outfit's
  number go over the worn one. When the course has loaded (the course
  manager's byte +0x34 set, then clear) and run for 30 more frames, the
  worn number goes back. If that never happens, it goes back after 1200
  frames anyway.
- The model stays for the rest of the shop, but the save and the next
  course see the worn number, and so does any power the game reads from
  it later (not checked: the shop has nothing to use one on). The game
  didn't write its save during the load.
- Only a save state or a game save made during those few seconds could
  keep the tried number. The game didn't save during the load.
- The tried outfit's number never changes in a room, so the other
  consoles never see it.

Tried from a state at the shop: X opened the outfits on the Hero's
Tunic. Right went to the Gust Garb, then the Hammerwear, and down showed
it in green. Right once more went to the Dunewalker Duds. Choosing them put them
in all sixteen slots, and Back from the outfits later returned to them.
Making the pictures for another outfit took about 4 ms each step.

Then on the Hammerwear in blue, Try it on closed the palette. After her
goodbye the travel was taken, the number went from 24 to 26, the shop
loaded, and the number was back to 24 about 200 frames later. The hero
stood by the fitting room in the Hammerwear in blue, and
`SaveData.bin` was untouched. In an earlier run with the number written
by hand, walking out of the shop loaded the town square in the Hero's
Tunic. The same run while hosting a room showed **Choose**, travelled
nowhere, and kept the number at 24 throughout.

Every one of the 36 outfits was then tried on the same way, one run
each. In each one the hero came out of the fitting room in that outfit,
the number went back to 24, and nothing went wrong. Talking to her
afterwards worked too.

`talk.rs` reads the talk window's text, the same way the soldier's lines
are seen (see Fast travel). A save state keeps the RomFS the game booted
with, so older states show her three choices.

The four-choice greetings she uses once a curse is unlocked (flag 157)
can't take a fifth choice, the game's menus stop at four.

## Pace

Switches on the **Tri-Force-Madness** page, saved to `comfort.txt` in
the data folder:

```
text = instant
scenes = as made
door saves = yes
autosave = yes
```

- **Show each page of text whole** (`text = instant`, on by default).
  While a page types, the program presses A for the player on every other
  frame, which is what the game takes as "show the rest". It never
  presses on a page the game marks as one that can't be hurried, and
  never during a choice. The player still presses A to turn the page.
- **Fast forward scenes you don't steer** (`scenes = fast`, off by
  default). While the game plays an event and no talk window is up, the
  emulator runs at fast forward, as holding Tab does, and the sound goes
  quiet as it does then. Never in a room, so the team's consoles stay in
  step.

What they read (`crates/tfh/src/pace.rs`):

- The talk window is `*(*0x7019A4 + 0x34)`. Its step is the byte at
  +0x8C: 1 typing, 2 waiting for a press, 3 and 4 a choice. The text
  object is `*(window + 0x68)`, and its byte +0x3F marks a page that
  can't be hurried.
- An event plays while `*(*0x6FEDD0 + 0x60)` isn't zero, and a course
  loads while the byte `*0x6FE0D0 + 0x34` is set.

- **Save a state at each stage door** (`door saves = yes`, on by
  default). As each stage of the Drablands starts, on your own, the
  state goes to the auto slot, slot 0 in the File menu, and the game
  window says so. When a stage goes wrong, loading it puts the hero back
  at the stage's door with what they had then. A stage starts when the
  course manager `*0x6FE0D0` holds a Drablands course (+0x14, 10 to 89),
  nothing loads (+0x34) and the stage (+0x18) has run between 45 and 104
  frames (+0x30), past the fade-in. Each stage is saved once until you go
  back to Hytopia, and a state loaded later in a stage doesn't count as
  its door. Tried in Deku Forest's first stage, with the test harness
  calling it as the app does: each of a team's three consoles saved once,
  between frames 19347 and 19406 of the walk in, and the state loaded
  back has the heroes on the stage's start pad with full hearts. The
  harness wrote its own state file where the app would fill the auto
  slot, so the app's own save and its message weren't run. The app saves
  only on your own; the course manager reads the same in a team. A solo
  stage itself wasn't entered.

- **Save the game by itself in Hytopia** (`autosave = yes`, on by
  default). On your own, the game makes its own save as each place in
  Hytopia settles, when what you hold changes and every five minutes
  there, with its quill in the top screen's corner while it writes. This is the game's real save, not a state; see
  [Autosave](#autosave).

They use the fork's `GameOverlay::input` (buttons pressed for the player,
never during a replay), `GameOverlay::turbo` and `GameOverlay::auto_save`,
which saves to slot 0 after the frame it asks in.

## Widescreen

Pick 16:9 or 21:9 as the top screen's shape in Zakuro's settings and the
game draws a wider scene instead of a stretched one. Zakuro tells the
program how wide the top screen shows (`GameOverlay::top_width`), and
`crates/tfh/src/wide.rs` writes that width over 240 as the aspect of both
of the game's perspectives after every frame: the camera manager
`*0x6FDF74`, perspectives at +0x120 and +0x1D8, aspect f32 at +0xAC,
1.6667 as made. The game reads it each frame, so the next one is wider.
The 2D parts, the talk window and the HUD, are still drawn for 400
pixels and stretch with the screen.

## Materials and the outfits you want

The **Tri-Force-Madness** page lists the materials you hold and every
outfit you don't own yet. Tick the ones you want and each shows the
rupees and materials it takes, green where you have enough. When you
have everything for a wanted outfit, the game window says so. The ticks
are kept in `wishlist.txt` in the data folder, by the outfits' labels.

In a room, the page also lists what each teammate holds, under their
nickname. A wanted outfit's missing material says which teammates have
some of it, and how many, so the team can plan whose runs to play for
which outfit. Without a room, or before any teammate's counts have come
in, that part isn't shown.

The names and recipes come from the game's own files at start:
`Archive/US/RegionBoot.szs` holds `MaterialName.msbt` and
`CostumeName.msbt` for each language and `Costume.byaml`, one recipe per
outfit in the same order as the names: rupees and `mtrl`, pairs of
material and count. A material's number in a recipe is its message's
plus 20. The names, and the page's own words, follow the console
language in Settings: French or Spanish, and English for any other.
What you have is read from memory: the store `*(*0x7006CC + 0x3C)`
holds the rupees at +0x4, a count per material at +0x8 (70 of them) and
a byte per outfit owned at +0x4E (42).

Each player's counts travel in their room note. The room keeps one note
per member and hands it to everyone, and the hero colours already use
it, so the program sends both parts together, joined by `;`, and only
when one of them changes. The counts' part is `mats=` followed by
`material:count` for each material held, such as `mats=3:12,17:4`, where
the material is its place in the counts. Nothing else from the save
goes out. A note longer than 1,024 bytes is ignored, and so is a counts
part with a material past 69, a count of 0 or over 255, the same
material twice, or anything else it can't read.

Checked headless with three runs of the test harness in one room, once
with French and once with Spanish as the console language. The test
save holds no materials, so Green's and Blue's counts were written into
memory partway through. Each run sent its note when it came in, and
Green and Blue sent theirs once more after the change. The other runs
had the new counts within a second. Each page listed the teammates'
materials by the game's own names in that language, and said which
teammate held a wanted outfit's missing materials.

## Discord

While the game runs and Discord is open, the player's profile says
Playing Tri-Force-Madness and, under it, two lines:

- Where they are and their party: the place in Hytopia or the level
  and stage in the Drablands, then "Solo" or how full the team is
  ("2 of 3").
- What their hero wears: the outfit, then its colour, by the palette's
  name for it or as `#RRGGBB`.

Hovering over the picture in a level gives the area and its number
(world and level). The names are the game's own, read at start from
its files in the player's language, so the program carries none of
them; without them it says "In Hytopia", "In the Drablands" or "Getting
ready", and leaves the outfit out. Playing alone shows too.
It goes when the program closes, as Discord clears what a program set
once its pipe closes. The picture is the one uploaded to the Discord
application, below. While a room has a free spot, friends get Discord's
**Invite to join** and **Ask to join**. A friend who takes an invite, or
is let in, has Tri-Force-Madness started or brought up, and it joins the
room on its own. Then Local Play from the sage as usual.

The **Tri-Force-Madness** page has the switch, kept in `discord.txt` in
the data folder:

```
discord = on
```

- **Show where you are on Discord** (`discord = on`, on by default).
  Off shows nothing and leaves Discord alone.
- Friends get the room's code in Discord's join secret, which Discord
  gives only to a friend who was invited or let in, and never shows. The
  opener's game still checks the code as it does for anyone
  ([netcode.md](netcode.md#rooms-and-codes)).
- A friend who asks to join shows on the page with **Let in** and
  **Not now**, and the game window says they asked.

### How it works

`crates/tfh/src/discord.rs` talks to the Discord app on the same PC over
its local pipe, `\\.\pipe\discord-ipc-0` to `-9`
(`$XDG_RUNTIME_DIR/discord-ipc-N` elsewhere), on a thread of its own so
the game never waits on it. There is no SDK to ship. Frames are a
little-endian opcode and length, then JSON
([pipe.rs](../crates/tfh/src/discord/pipe.rs)). After the handshake it
subscribes to `ACTIVITY_JOIN` and `ACTIVITY_JOIN_REQUEST`, and sends
`SET_ACTIVITY` whenever what it would show changes. When Discord closes
or isn't running, it tries again every 5 seconds. `DISCORD_INSTANCE_ID`
picks one pipe, as Discord's own SDKs do, for a second Discord client.

- The place is read from the course manager `*0x6FE0D0`: the course at
  +0x14 and the stage at +0x18, counted from 1. The game's course list
  goes 1 the castle, 2 the town, 3 indoors in town and 4 the Coliseum,
  then ten to an area in the Drablands, its four levels first: 10 to 13
  the first area, 20 to 23 the second, up to the eighth.
- The names come from `Archive/US/RegionBoot.szs`, the player's
  language's folder ([names.rs](../crates/tfh/src/discord/names.rs)):
  `FieldName.msbt` has the areas in the order of their worlds, each
  labelled `sys_field_` and a word; `LocationName.msbt` has every place,
  a level's label starting with its area's word, the levels in their
  order, and the town's places by their courses' labels;
  `CostumeName.msbt` has the outfits by number, the number the hero's
  look keeps (see [Hero colours](#hero-colours)).
- The colour is the player's own from the Hero colours page or,
  without one, the game's for their slot in the team, green on their
  own. On their own it stays their own hero's colour whichever Doppel
  they steer. In a room where the host decides the colours, the line still
  says the player's own wish.
- Each line is cut at 128 characters, and the presence goes to Discord
  only when something in it changed.
- The room comes from the fork's `GameOverlay::room_joined`, called with
  the room's code, which a friend comes in with on their own room
  server.
- The join secret is `<party> <code>`. Only the secret carries the code,
  and Discord hands it only to a friend who was invited or let in. The party id is 16 random hex
  digits; a member who came in through Discord takes the party of the
  secret they joined with, so Discord counts them together. With three
  in the room there's no secret, so nobody else is offered a place.
  Nor is there one past 128 bytes, the most the old Discord library
  took; a code is far shorter.
- A friend's game hears `ACTIVITY_JOIN` with the secret and returns the
  room from `GameOverlay::join_room`, which Zakuro asks between frames,
  paused or not. Zakuro brings its window up, leaves the room it's in
  and joins that one.

**Starting the game for an invite.** Discord starts a game that isn't
running by opening `discord-<application id>://`. Each time the game
starts with Discord on, it writes what that runs under
`HKCU\Software\Classes\discord-<application id>`
([launch.rs](../crates/tfh/src/discord/launch.rs)): the program, the
options it was started with (less `--room`, `--room-host`,
`--room-server`, `--headless` and the state ones), and the game it's
playing. So a friend must have played once with Discord on before an
invite can start their game. The secret never goes on the command line;
the started game hears it over the pipe. On Linux and macOS nothing is
registered yet, so the friend starts the game themselves before
accepting.

**The application.** The presence shows under a Discord application made
on the Developer Portal. Discord says Playing and the application's
name, so it is named Tri-Force-Madness. Its id is given when the program
is built:

```powershell
$env:TFM_DISCORD_APP = '<application id>'; cargo build --release -p tfh
```

The release workflow takes it from the repository variable `DISCORD_APP`.
A build without it has no Discord, and the page says so. The picture
goes in the application's Rich Presence art under the name `icon`, a PNG
or JPEG of 512 pixels or more; the program's icon, made larger, does.

### Tested

On one PC, against a stand-in for Discord's pipe: a short script on
`discord-ipc-7` that answers the handshake and commands, sends the host
an `ACTIVITY_JOIN_REQUEST`, and gives any later client `ACTIVITY_JOIN`
with the host's newest secret as it subscribes. Both instances ran with
`DISCORD_INSTANCE_ID=7`.

- With room codes: a room server on this PC (`--room-server`), both
  instances given it with `--server`. Red opened a room (`--room-host`)
  and showed "In a room", 1 of 3, with the secret `<party> <code>`;
  no address showed anywhere in what was sent. Red's run registered
  `"<exe>" --mute --nick Red --server <address> --settings <file>
  --data <folder> "<game>"`, keeping `--server` and leaving out
  `--room-host`. Green was started with that command, its nickname and
  folders made Green's, as Green's own run would have registered it.
  It heard the secret, came into Red's room by itself, and both then
  showed the same party at 2 of 3.
- Before codes, with the address in the secret, the same run passed,
  and so did one with Green already in a room of its own when the
  invite came, 3 seconds after Green showed that room: Green left it,
  joined Red's, and kept Red's party. That path hasn't been run again
  with codes. The windows were on a desktop of their own, so the window
  coming up wasn't seen.

Not tested yet:

- The real Discord app: Playing Tri-Force-Madness on the profile and
  its going when the program closes, the place, party, outfit and colour
  lines and the hover on the picture, the card friends see, its picture, the invite
  and Ask to Join buttons, Discord's own request card, and Discord
  starting the game through `discord-<id>://`. That needs the
  application id, and the whole invite flow needs a second Discord
  account. Discord's documents still describe join secrets over the
  local pipe but point new games to the Social SDK; whether an
  application Discord hasn't reviewed gets the buttons is open.
- The stage in a level, counted from 1 as it is in town; no state
  saved inside a stage was at hand.
- The 128-byte limit, taken from the old library, not checked against
  Discord now.
- **Let in** and **Not now** on the page, which send
  `SEND_ACTIVITY_JOIN_INVITE` and `CLOSE_ACTIVITY_REQUEST`.
- Joining with a room code; the runs above were from before codes,
  with a room on the same PC.
- Linux and macOS.

## Updates

The program looks for a newer Tri-Force-Madness on the project's GitHub
Releases each time it starts, and when asked. It updates the program
alone: no game code, game data or recompiled library is ever
downloaded, and the game stays as the player recompiled it.

When there's a newer release, a window shows its version and notes, with
**Update**, **Later** and **Skip this version**. **Update** downloads
the release's zip, checks it against the release's `SHA256SUMS.txt`,
takes `Tri-Force-Madness.exe` out of it and writes it next to the
running one as `Tri-Force-Madness.exe.new`. Windows lets a running
program be renamed but not overwritten, so the running one becomes
`.exe.old` and the new one takes its name; if that second step fails,
the old one is put back. Any failure before then, a download cut short,
a checksum that doesn't match or a folder that can't be written, leaves
the program as it was. Then **Restart now** starts the new program with
the same command line, once no game is running, so nothing unsaved is
lost. Otherwise it starts with the next launch. The new program removes
the `.old` file once the old one has closed.

At the title the offer is a button on the bottom screen instead of the
window: a small copy of the Start Game plate in the top-right corner,
across from the help button, reading "Update" in the game's language,
with the game's own update badge beside it. The pieces come from the
player's copy, the `BtnTitle*` pictures and `IconUpdate00` in
`Archive/Common/Lyt_Title.arc` stacked the way its `Mn_Btn00` layout
stacks them for Start Game, with the letters in `MessageFont.bffnt`.
They're put together once into one picture, drawn as one quad
(`plate.rs`, shared with the name's plate). One touch downloads and installs the update as
**Update** does, the plate reads "Updating..." meanwhile, and the program
restarts as soon as the new one is in place, since no save is open to
lose yet. That touch never reaches the game, and A still starts the
game. Going on into the game passes the offer by, as **Later** does.
The window shows instead when the pieces can't be read, when the
update needs the game recompiled (the window says how), and for a
download that fails.

"At the title" is the game's state at `0x7006CC` still being 0, before
a save loads, so the plate also shows over the boot dialogs and the
opening narration. On a new data folder the first-boot dialogs cover
that corner.

A release says in `library.txt` what its game library has to be built
with: 3dsrecomp's generation and the mark of our own C in `overrides/`.
When either differs from the running build's, the window says that the
game needs recompiling after the update. The game list then offers
**Recompile outdated**, as for any library from an older build. The
updater never starts a recompile.

A recompile keeps every compiled piece whose C file, headers, compiler
version and flags are the same as last time (3dsrecomp's `compile.rs`),
and compiles only the rest. An update that changes only the inside of
our overrides compiles those files and links again, which took 7
seconds in a test against about 7 minutes for all 263 files on the same
PC. An update that adds or drops an override, a new 3dsrecomp
generation, or a library that learned new functions while playing
changes a shared header, so everything compiles again.

Checked on a copy of the game's generated C: built again unchanged, it
reused everything in a second; with one file changed, only that file
compiled; with a header changed, all 263; stopped after 40, the 43 that
had finished were kept and the other 220 compiled on the next run.
Compiling the same file twice with an empty Zig cache gives the same
code. The two objects differ only in Zig's note of its temporary file's
name and that note's checksum.

Settings, at the end, has **Updates**: the start-up check (on by
default) and **Check now**. The choices are kept in `updates.txt` in the
data folder:

```
check at start = on
skip =
```

- `check at start = off` checks only when asked.
- `skip = 0.2.0` is a version the start-up check passes over. **Check
  now** still offers it.

Any failure to check, such as no connection, no releases yet, or a
private repository that answers 404, reads as "No update found."
when the player asked, and shows nothing at start. The reason goes to
the log.

What it trusts:

- Only HTTPS, through Windows' own TLS and certificate store
  (`ureq` with `native-tls`, which is schannel on Windows; nothing else
  in the lock did HTTP).
- Redirects are followed by hand, and every hop has to be on
  `api.github.com`, `github.com`, `objects.githubusercontent.com` or
  `release-assets.githubusercontent.com`.
- A download may not be bigger than the size the release lists for it.
- The zip has to match its SHA-256 before anything is unpacked, and
  `library.txt` has to match its own before it's read.
- The only file it ever runs is the exe it took out of that zip.
- Every request sends the same user agent, `Tri-Force-Madness`, and
  nothing about the player.

The zip reader handles stored and deflated entries, with folders parted
by `/` or by `\` as Windows PowerShell 5.1 writes them. It checks each
file's CRC and size.

### Making a release

`.github/workflows/release.yml` runs on a `v*` tag:

1. It builds `tfh` in release and fails if the tag doesn't match the
   version in `Cargo.toml`.
2. It zips `Tri-Force-Madness.exe`, `README.md`, Zakuro's licence and
   the title font's OFL as `Tri-Force-Madness-<version>-windows-x64.zip`.
   `LICENSE` goes in too, once the repo has one.
3. It writes `library.txt` with `Tri-Force-Madness.exe
   --library-needs`, then `SHA256SUMS.txt` over both.
4. It leaves a draft release with the three files, its notes taken from
   the tag's message.

To make one, raise `version` in the root `Cargo.toml`, commit, then
`git tag -a v0.2.0` with the release notes as the message, and push the
tag. Publish the draft once it reads right. The updater only sees
published releases, as it asks for `releases/latest`.

### Tested

`cargo test -p tfh update` runs against a release feed held in memory,
with zips made by the test:

- a newer release is offered, with its notes, and its exe ends up in
  place;
- the same or an older version finds nothing;
- a zip that doesn't match its checksum, or a download that never
  arrives, leaves the program and its folder as they were;
- offline, or a release with no zip, finds nothing quietly;
- a release whose `library.txt` differs says to recompile.

Also run once by hand:

- the real request to this repository's `releases/latest` while it's
  private, which answers 404 and finds nothing;
- a release file of another public repository, fetched through its
  redirect to `release-assets.githubusercontent.com`;
- a download over the size limit, and a plain `http://` address, both
  refused;
- the release job's packaging step run locally with Windows PowerShell
  in place of `pwsh`, then that zip, `SHA256SUMS.txt` and `library.txt`
  served to the updater as version 9.0.0, which put the built exe in
  place.

The title's plate: `cargo test -p tfh plate` checks that a touch on it is
kept from the game until it lets go, that a touch held from before it
showed stays the game's, and that a window's corner pieces run on along
its sides. Its look was checked in the headless harness, drawn over the
title screen in English, French and Spanish and while updating, next
to Start Game.

Not tested yet: the workflow on GitHub itself (it needs a tag pushed),
**Restart now** in the running program, and the plate's download and
restart against a real release, as the repository is still private and
its feed answers 404.

## Players on one keyboard

Each window can keep its own settings, keys included, and take its keys
while another window is in front:

```
Tri-Force-Madness.exe ... --settings players/red.toml --shared-keyboard
```

- `--settings FILE` keeps the window's settings in that file. The first
  time it starts from the shared settings, with a console id of its own.
- `--shared-keyboard` sends the keys this window binds to its game even
  when it isn't the window in front. Give each player's window different
  keys and three people can play on one keyboard.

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
- a way for the program to have the game run its own code (see [Calling the game from the program](#calling-the-game-from-the-program));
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

## Calling the game from the program

Some features need the game to do something only its own code can, such
as travelling: the travel function at 0x5670B8 also starts the scene
manager's fade and tells another object, so writing the course request
into memory isn't enough. The program can only read and write memory, so
it leaves a request in a mailbox and an override in the game's library
carries it out.

- The mailbox is at 0x7DBF00, in the part of the last page of the game's
  `.bss` that the game never uses: `.bss` ends at 0x7DB28C and the page at
  0x7DC000, and the bytes between stay zero in every saved state. The
  first word says what the request is doing (0 nothing, 1 waiting, 2 taken,
  3 refused), and what the request needs follows it.
- The overrides are C in `crates/tfh/overrides/`, one file per feature. The
  program hands them to Zakuro (`GameOverlay::overrides`, with the game's
  program id), and Zakuro's recompile builds them into the library like
  any other 3dsrecomp override (`docs/overrides.md` in the recompiler).
- Zakuro writes a mark next to the library it built with them
  (`<library>.program`, a hash of the files). A library without the mark,
  or with another one, shows as outdated in the library list, and starting
  the game says to recompile it. Until then the requests wait and the
  program says why.

To build a library with them by hand:

```
CC=<path to gcc> 3dsrecomp build <dump> <dir> --overrides crates/tfh/overrides
```

### Fast travel

The soldier at the town's south exit asks "Do you wish to leave this
town?". His question gets a third answer, **Show me the way**, before
"I'm staying." (which B picks). It asks where to, with the town square,
the costume shop, the castle and "Never mind", and he answers with a line
such as "To the costume shop, then!". When that talk closes, the game
travels there with its own fade and loading screen. It's there in
English, French and Spanish, and works on your own only.

Each place is a course, stage and entrance the game uses itself: (2, 1,
1), (3, 2, 0) and (1, 1, 0).

- `crates/tfh/src/gate.rs` adds his messages and flow the same way the
  costume shop's are added: a copy of his two-answer question with the
  count at 3, its answers, the where-to question with four, and his three
  lines. In the flow, the new answer leads to the where-to question,
  whose four-way branch leads to his lines (and on to the talk's end) or
  back to his own "I'm staying." way.
- After each frame `talk.rs` reads the talk window's text, `*(*(*0x7019A4
  + 0x34) + 0x68) + 0x8`, while a talk window is up. When one of his lines
  appears, `travel.rs` leaves the request in the mailbox. Without the
  talk window check a loaded state would travel again, since the text
  stays in the buffer after the window closes.
- The request waits while the talk is up and goes once it closes. The
  600 frames it may wait before it's dropped don't count while a talk
  window is up.

`overrides/travel.c` replaces the course manager's update at 0x5672DC,
which runs once a frame. If a request waits and nothing is moving the
game, it marks the request taken and calls the travel function with the
course manager and the mailbox's place (the word after the state: course
u32, stage u16, entrance u16), as a door would, then runs the game's own
update. Nothing is moving the game when no course request is pending
(+0x1C), nothing loads (+0x34), the game isn't paused (+0x37), the scene
is up (`*(*0x700F4C + 0x2C)`, the update's own check), no event plays
and no talk window is up. A request that waits 600 frames is dropped, and
the game window says so.

The travel comes before the update and not after: `CALL` leaves an
override when the host has to take over partway through the call, and
the update reaches far enough that it does every frame, so code after it
never ran.

Tried from a state in the town: to the costume shop and the castle hall
(other courses), and to the town square (the same course, which the
travel function handles on another path). Each faded out, loaded and
arrived at the course, stage and entrance asked for. With a talk window
up, the request waited and was dropped after 600 frames.

Tried through the soldier on a patched boot: his question showed three
answers, the where-to question four, and picking the costume shop made
him say his line. The request waited while his line was up; closing it
faded out, loaded, and arrived at (3, 2, 0). As with the costume shop, a
save state keeps the text the game booted with, so states saved before
the change show his two answers. "Never mind" leads to his own "I'm
staying." reply, and the talk closes with nothing sent.

### The sage's menu

The sage at the castle's Drablands door asks where to seek allies. On a
3DS he offers Local Play, Online Play, Download Play and Never mind. On
a PC only rooms work, and they go through Local Play, so he offers three
answers: the game's own **Online Play**, which leads where Local Play
did (Create a team and Join a team, see
[netcode.md](netcode.md#from-the-games-own-menus)), **Change colour**,
and **Never mind**, which B still picks.

`crates/tfh/src/sage.rs` changes his text and flow the way `gate.rs`
changes the soldier's: a copy of his question with the count at 3, his
Online Play and Never mind copied after it with Change colour between
them, and his four-way branch replaced by a three-way one with Local
Play's way, ours and Never mind's.

Change colour is there because a team meets in the castle's lobby, far
from the costume shop. His line for it ("A new colour? Hm, very
well...") opens the same palette as the shop's (see Hero colours), on
the outfit the hero wears. A colour is worn and sent to the room as soon
as the cursor is on it, as at the shop. Trying an outfit on would take
the hero to the shop, so the palette's shirt button is hidden here and
only the colours show. Once the palette closes, the player's A brings up
his last word ("In my day a hero had one colour, and was glad of it"),
the same whether a colour was kept or not, and the talk ends. Both are plain flow nodes, two message nodes after
the new branch, so nothing is pressed for the player and they read the
same in a room. His words are in `crates/tfh/src/sage_colour.rs`, in
English, French and Spanish, which also watches for his line the way
`shop.rs` watches for hers.

A player already in a team who talks to him gets Local Play's question
instead, whether to give up looking for allies online. It gets Change
colour too, between "I give up." and "Never give up!", with the same
line, palette and last word, so a player waiting for teammates can change
colour without leaving. The new colour goes out in the player's room
note at once and every console in the team draws it on their hero.

On your own he asks whether to travel with Doppels instead, from
`NpcMatchingPuppet`: Let's do this!, Can you explain? and I'm not ready.
Change colour goes before I'm not ready. Once the Doppels are awake he
asks again with I need to disband. as well; a menu holds four answers, so
there Can you explain? makes way for Change colour, as his first question
still has it. The palette colours the hero the player steers: their own,
or the blue or red Doppel, whose colour is the blue or red team colour of
the Hero colours page. Which hero is steered is a number from 0 to 2 at
`0x3C0` in the object `0x6FDF74` points to; it followed the Doppel
panels from green to blue, red and back in the castle. Both questions
share `add_question` and `branch_ways` with the others.

The sage that Local Play leads to then talks about playing online. Four of
his lines said local wireless: his question, the line asking whether to
give up, the explanation, and the line about wireless being switched off.
They are replaced with lines of our own in his voice, in all three languages,
keeping the game's colours and its answer counts. His other lines (team
created, team full, connection error) say nothing about how the game
connects, so they stay as the game has them. The lobby's bottom screen
names how a team plays, and it now uses the game's own words for online
play where it would say Local Play. When no team is formed, it still
says the game's "Not currently communicating", which is true either way.

Create a team and Join a team each lead to a question of ours first.
Create a team asks whether the team is **Open to all** or **Friends
only**, and Join a team whether to **Find a team** or **I have a code**.
Never mind, which B picks, ends the talk. Open to all and Find a team
lead to the game's own ways for Create and Join. Friends only and I
have a code lead to copies of those ways that end on lines of ours: his
line giving the secret team's code, and his line for a code no team
has. `crates/tfh/src/sage_rooms.rs` adds the lines and the copied ways
in all three languages, and `crates/tfh/src/team_code.rs` draws the code
under his line, the box the code is typed in and the code on the pause
page (see [netcode.md](netcode.md#from-the-games-own-menus)).

As with the soldier, a save state keeps the text the game booted with,
so a state saved before the change still shows the answers it had. A
player saw the two answers in a running game. The new lines were checked
headless by reading back the files laid over the game in all three
languages; they haven't been seen on screen yet. The team questions and
their lines were seen in English in headless runs over the room server:
a public team of three, a team of three kept to friends and joined by
its code, and two wrong codes. Those runs typed the code for the
player, so the typing box and the code drawn under his line haven't
been seen in a window yet.

Change colour was checked headless from a fresh boot in each language,
walking from the castle hall past the guard into the lobby: the three
answers, his line with the palette open, Wear it and Back, his last
word, and the talk ending. Online Play still leads to Create a team
and Join a team, and Never mind to his goodbye. In a room with a second
console, every colour the cursor stopped on reached the other console as
the host's note and was applied there. The answer is in his question
before a team forms; whether a player already in a formed team can
still reach it wasn't checked.

### Autosave

The game saves only at its own points. On your own, the program also
has it save in Hytopia (`crates/tfh/src/autosave.rs`), through the
function the game's own code calls to save, so what lands in `SaveData.bin` and `SaveExtra.bin` is
exactly what the game's own save writes.

- The save manager is `*0x700CB4`. Its state at +0x40 is 1 or less while
  it's idle; +0x14 is the save buffer (`SaveData.bin`, 0x2C00 bytes) and
  +0x18 the `SaveExtra.bin` one. Its update at 0x54B554 runs once a
  frame.
- The game's save is `0x54A2C4(manager, 1, 0)`, as the game calls it at
  0x24A7A4 and 0x24A154. It refuses while the manager is busy, gathers the
  player's progress into the buffers (0x54AD2C), and compares their CRCs
  (+0x1FC, +0x19FC, +0x2BFC, and +0x3FC of the extra buffer). Only when
  one changed does it set the write flags (+0x20) and the state to 0xB,
  which the next updates write out (0xB, 0xE, then 1 again). So asking
  often costs nothing when nothing changed.
- Writing the state alone (+0x40 = 10) writes a stale buffer and skips
  `SaveExtra.bin`. The gather is what makes it current.

The program asks when the player is in Hytopia (course 1 to 9 at
`*0x6FE0D0 + 0x14`), the place has settled (nothing loads at +0x34 and
the stage has run 60 frames at +0x30), and nothing is moving the game:
no talk window, no event, and the save manager ready (+0x10, +0x32) and
idle. It asks once each time a place settles after a load, coming back
from the Drablands to the same place included, when the player's store
(`*(*0x7006CC + 0x3C)`, 0x78 bytes: rupees, materials, outfits) differs,
and after five minutes in Hytopia. Never in a stage, a scene, a loading
screen or a room.

The request is the word at 0x7DBF10, after travel's (0 nothing, 1
waiting, 2 taken). `overrides/autosave.c` replaces the save manager's
update: if a request waits and no stage loads and no event plays, it
marks the request taken, calls the save function, and runs the update.
As with travel, `CALL` may leave the override partway through the call,
so the request is marked first and the program learns the rest from the
manager: when its state goes past 1 within 30 frames, the game writes,
and the quill shows until it's idle again. A request the game doesn't
take in 600 frames (a library without the override) is dropped.

#### The quill

The game's save quill is in `Archive/Common/Lyt_Game.arc`, layout
`Gm_Throbber00.bflyt`, group `G_Save_00`:

- `N_Save_00` holds `P_SaveIcon_00` (33 by 30, `MW_SaveIcon_00` in one
  dark brown at alpha 145, the shadow), and under it `P_SaveDot_00` (16
  by 16, `MW_SaveIcon_02` in ink brown, at (3, 3)), `P_SaveIconU_00`
  (`MW_SaveIcon_01`, the blue quill) and `P_SaveIconO_00`
  (`MW_SaveIcon_00`, the pink one), both at (-1, 0).
- `Gm_Throbber00_In` grows `N_Save_00` from nothing in 5 frames, `_Loop`
  (60 frames) moves the quill 10 points left and back with a small
  wobble and grows the ink dot, and `_Out` shrinks it away in 5 frames.
  The same layout's `G_Communication_00` is the spinner the game shows
  while it waits for other consoles.
- In the game the layout is the part `L_Throbber_00` (PartsThrobber,
  constructor 0x3775E4), which plays the quill when its byte +0x3C is 1.
  The talk window holds one at +0xB4 and starts it from an event's
  command (0x201DB8), but only inside an open talk window, and the
  other owner, the lag form `Ld_Throbber_T` (UI slot +0x14), dims the
  whole screen. Neither fits a save made in passing.

So the program draws it itself (`crates/tfh/src/quill.rs`): the three
pictures read from the player's dump, laid out and moved as the layout
and its animations say, 28 points in from the top screen's bottom right
corner. It shows for one loop at least and goes once the write is done.
This uses the fork's `GameOverlay::top_screen`, which draws over the top
screen as `bottom_screen` does over the bottom one.

The quill's pictures are stored turned a quarter (flag 4 in the image
block's last byte), where most layout pictures, the palette's among them,
are stored transposed (flag 8). Read as transposed, a turned one comes out
upside down, so `art::layout_picture` flips it back.

Tried headless from a state in the costume shop, with a library built
with the override. Settling there asked once; the game took the request
the next frame, found nothing changed and wrote nothing. With the rupees
changed in memory, the next request wrote `SaveData.bin` (and
`SaveExtra.bin`, with the same bytes), the manager was idle again a frame
later, and the quill played its loop over the shop for about a second.
Fast travel to the town square asked again once it settled and wrote
nothing. Switched off, nothing was asked. Not yet tried in a real window,
and the five-minute timer wasn't waited out.

Hero colours aren't in the game's save (they're in `hero-colours.txt`),
so changing colour doesn't call for one.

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
